use super::{
    musicxml::{children, parsed, text},
    spacing::text_width,
    *,
};
use roxmltree::Node;
use std::collections::BTreeMap;

#[rustfmt::skip]
const SPELLED: &[(char, &str)] = &[
    ('\u{e040}', "|:"), ('\u{e041}', ":|"), ('\u{e094}', "("), ('\u{e095}', ")"),
    ('\u{e201}', "┌"), ('\u{e203}', "┐"), ('\u{e51c}', "8vb"), ('\u{e52b}', "pp"),
    ('\u{e52c}', "mp"), ('\u{e52d}', "mf"), ('\u{e66e}', "R.H."), ('\u{e6ae}', "Crotales"),
    ('\u{e6d0}', "Timpani"), ('\u{e6d1}', "Snare drum"), ('\u{e6d2}', "Snare drum (snares off)"),
    ('\u{e6db}', "Tambourine"), ('\u{e6f2}', "Claves"), ('\u{e6f8}', "Castanets"),
    ('\u{e700}', "Triangle"), ('\u{e720}', "Crash cymbals"), ('\u{e871}', "ø"),
    ('\u{ea5c}', "6+"), ('\u{ea6c}', "+"), ('\u{eb60}', "↑"), ('\u{eb61}', "↗"),
    ('\u{eb71}', "↗"), ('\u{eb62}', "→"), ('\u{eb64}', "↓"), ('\u{eb73}', "↘"),
];

// Strip escaped font tags and spell out signs with no Alto glyph.
fn plain(s: &str) -> String {
    let mut words = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '<'
            && let Some((tag, tail)) = chars.as_str().split_once('>')
            && matches!(tag.split_whitespace().next(), Some("font" | "/font"))
        {
            chars = tail.chars();
        } else if let Some((_, spelled)) = SPELLED.iter().find(|s| s.0 == c) {
            words.push_str(spelled);
        } else {
            words.push(c);
        }
    }
    words
}

fn beat(value: i8) -> u16 {
    if value <= 0 {
        spacing::head(value)
    } else {
        0xeca1 + 2 * value as u16
    }
}

// Name the instruments of a percussion picture, and the material of a stick.
fn percussion(e: Node) -> String {
    let named = |n: Node| match n.text().map(str::trim) {
        Some(s) if !s.is_empty() => Some(s.to_owned()),
        _ if n.first_element_child().is_none() => Some(n.tag_name().name().to_owned()),
        _ => None,
    };
    let names = e.descendants().skip(1).filter(Node::is_element);
    names.filter_map(named).collect::<Vec<_>>().join(" ")
}

// Name each retuned string, as in "6 = D".
fn scordatura(e: Node) -> String {
    let string = |a: Node| {
        let step = musicxml::step_index(text(a, "tuning-step")).ok()?;
        let alter = musicxml::alteration(text(a, "tuning-alter")).unwrap_or(0);
        let name = views::pitch_name(step, alter);
        Some(format!("{} = {name}", a.attribute("string")?))
    };
    children(e, "accord")
        .filter_map(string)
        .collect::<Vec<_>>()
        .join(", ")
}

// Groups of notes on each side of a relation, such as swing eighths.
fn tempo_notes(e: Node) -> String {
    let mut s = String::new();
    for n in e.children().filter(Node::is_element) {
        if n.has_tag_name("metronome-relation") {
            s.push_str(" = ");
        } else if n.has_tag_name("metronome-note") {
            let Some(v) = musicxml::value(text(n, "metronome-type")) else {
                continue;
            };
            let beam = text(n, "metronome-beam");
            match (v, beam) {
                (3, "begin") => s.push('♫'),
                (3, "end") if s.ends_with('♫') => (),
                _ => s.extend(char::from_u32(beat(v).into())),
            }
            s.extend(children(n, "metronome-dot").map(|_| '𝅭'));
            if children(n, "metronome-tuplet").any(|t| t.attribute("type") == Some("stop")) {
                s.push_str(match text(e, "actual-notes") {
                    "3" => "³",
                    "5" => "⁵",
                    _ => "",
                });
            }
        }
    }
    s
}

fn tempo(e: Node) -> String {
    if children(e, "metronome-note").next().is_some() {
        return tempo_notes(e);
    }
    let mut s = String::new();
    for c in e.children() {
        match c.tag_name().name() {
            tag @ ("beat-unit" | "per-minute") => {
                if !s.is_empty() {
                    s.push_str(" = ");
                }
                match musicxml::value(text(c, tag)) {
                    Some(v) => s.extend(char::from_u32(beat(v).into())),
                    None => s.push_str(text(c, tag)),
                }
            }
            "beat-unit-dot" => s.push('𝅭'),
            _ => (),
        }
    }
    s
}

// SMuFL names that a file may use for a sign of its own.
#[rustfmt::skip]
const NAMED: &[(&str, char)] = &[
    ("segno", '\u{e047}'), ("coda", '\u{e048}'), ("gClef", '\u{e050}'), ("fClef", '\u{e062}'),
    ("cClef", '\u{e05c}'), ("repeat1Bar", '\u{e500}'), ("fermataAbove", '\u{e4c0}'),
    ("fermataShortAbove", '\u{e4c4}'), ("fermataLongAbove", '\u{e4c6}'),
    ("breathMarkComma", '\u{e4ce}'), ("caesura", '\u{e4d1}'), ("ornamentTrill", '\u{e566}'),
    ("ornamentTurn", '\u{e567}'), ("ornamentMordent", '\u{e56d}'), ("dynamicPiano", '\u{e520}'),
    ("dynamicMezzo", '\u{e521}'), ("dynamicForte", '\u{e522}'), ("stringsDownBow", '\u{e610}'),
    ("stringsUpBow", '\u{e612}'), ("stringsHarmonic", '\u{e614}'), ("pluckedDamp", '\u{e638}'),
    ("pluckedDampAll", '\u{e639}'), ("keyboardPedalPed", '\u{e650}'),
    ("keyboardPedalUp", '\u{e655}'), ("miscEyeglasses", '\u{ec62}'),
];
// The sign or the words of an element outside the format's own list.
pub fn other(e: Node) -> String {
    let name = e.attribute("smufl").or(e.text()).unwrap_or("").trim();
    match NAMED.iter().find(|s| s.0 == name) {
        Some(s) => s.1.into(),
        None => plain(e.text().unwrap_or("")).trim().into(),
    }
}

fn symbol(c: char) -> Option<u16> {
    Some(match c {
        '𝄋' | '\u{e04a}' => 0xe047,
        '𝄌' => 0xe048,
        '𝄎' => 0xe500,
        '𝄏' => 0xe501,
        '𝄐' => 0xe4c0,
        '𝄑' => 0xe4c1,
        '𝄞' => 0xe050,
        '𝄪' => 0xe263,
        '𝄫' => 0xe264,
        '♩' | '\u{e1f1}' => 0xeca5,
        '♪' => 0xeca7,
        '♫' => 0x266b,
        '𝅜'..='𝅘𝅥𝅲' => beat((c as i32 - '𝅝' as i32) as i8),
        '𝅭' => 0xecb7,
        '\u{e0a1}' => 0xe0a0,
        '\u{eca2}' | '\u{eba7}' => 0xe0a2,
        '\u{e550}'..='\u{e552}' | '\u{e8e2}' | '\u{ed21}' => 0xe551,
        // Tuplets and figured bass share the time signature digits.
        '\u{e880}'..='\u{e889}' => 0xe080 + (c as u16 - 0xe880),
        '\u{ea50}'..='\u{ea52}' => 0xe080 + (c as u16 - 0xea50),
        '\u{ea54}' => 0xe083,
        '\u{ea55}' => 0xe084,
        '\u{ea57}' => 0xe085,
        '\u{ea5b}' => 0xe086,
        '\u{ea5d}' => 0xe087,
        '\u{ea64}' => 0xe260,
        '\u{ea65}' => 0xe261,
        '\u{ea66}' | '\u{ed62}' | '\u{ed36}' => 0xe262,
        '\u{e000}'..='\u{f8ff}' if font::lookup(c as u16).is_some() => c as u16,
        _ => return None,
    })
}

// The first control characters switch the style of the words after them.
fn style(c: char) -> Option<&'static str> {
    let i = (c as usize).wrapping_sub(1);
    ["", "bold", "italic", "bold italic"].get(i).copied()
}

fn styled(e: Node, bold: bool) -> char {
    let bold = e.attribute("font-weight").map_or(bold, |w| w == "bold");
    let italic = e.attribute("font-style") == Some("italic");
    char::from(1 + u8::from(bold) + 2 * u8::from(italic))
}

enum Run<'a> {
    Words(&'a str),
    Style(&'static str),
    Sign(u16, f32),
}

// Use the same advances for measuring and drawing mixed text.
fn runs(s: &str, size: f32, large: bool, mut draw: impl FnMut(f32, Run)) -> f32 {
    let mut x = 0.;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        let (run, advance) = match (style(c), symbol(c)) {
            (Some(style), _) => (Run::Style(style), 0.),
            (_, Some(code)) => {
                let dynamic = (0xe520..=0xe526).contains(&code);
                let (scale, gap) = if dynamic { (0.5, 0.) } else { (0.56, 0.58) };
                let scale = size * scale;
                (Run::Sign(code, scale), (font::glyph(code).0 + gap) * scale)
            }
            _ => continue,
        };
        let words = &s[start..i];
        let width = text_width(words, size, large);
        draw(x + width / 2., Run::Words(words));
        x += width;
        start = i + c.len_utf8();
        draw(x, run);
        x += advance;
    }
    let width = text_width(&s[start..], size, large);
    draw(x + width / 2., Run::Words(&s[start..]));
    x + width
}

impl Mark {
    pub(super) fn new(staff: usize, time: u32, kind: &str, text: String, below: bool) -> Self {
        Self {
            staff,
            time,
            kind: kind.into(),
            text,
            below,
            dx: 0.,
            nashville: None,
            line: LineEnd::default(),
            color: None,
            round: false,
        }
    }
    pub fn width(&self, size: f32, large: bool) -> f32 {
        self.text
            .lines()
            .map(|s| text_width(s, size, large))
            .fold(0., f32::max)
    }
}

// Chord kinds in words and in symbols.
#[rustfmt::skip]
const KINDS: &[[&str; 3]] = &[
    ["major", "", ""], ["minor", "m", "-"], ["augmented", "aug", "+"], ["diminished", "dim", "°"],
    ["major-seventh", "Maj7", "△7"], ["minor-seventh", "m7", "-7"],
    ["diminished-seventh", "dim7", "°7"], ["augmented-seventh", "aug7", "+7"],
    ["half-diminished", "m7♭5", "ø"], ["major-minor", "mMaj7", "-△7"],
    ["major-sixth", "6", "6"], ["minor-sixth", "m6", "-6"],
    ["major-ninth", "Maj9", "△9"], ["minor-ninth", "m9", "-9"],
    ["major-11th", "Maj11", "△11"], ["minor-11th", "m11", "-11"],
    ["major-13th", "Maj13", "△13"], ["minor-13th", "m13", "-13"],
    ["dominant", "7", "7"], ["dominant-ninth", "9", "9"], ["dominant-11th", "11", "11"],
    ["dominant-13th", "13", "13"], ["suspended-fourth", "sus4", "sus4"],
    ["suspended-second", "sus2", "sus2"], ["power", "5", "5"],
];

fn harmony(n: Node, numbers: Option<Staff>) -> String {
    let kind = text(n, "kind");
    if kind == "none" {
        return "N.C.".into();
    }
    let known = KINDS.iter().find(|k| k[0] == kind);
    let [_, words, symbols] = known.copied().unwrap_or([kind; 3]);
    let k = children(n, "kind").next().unwrap_or(n);
    let kind = if k.attribute("use-symbols") == Some("yes") {
        symbols
    } else {
        k.attribute("text").unwrap_or(words)
    };
    let name = |tag, alter| {
        let step = text(n, tag);
        let Ok(i) = musicxml::step_index(step) else {
            return step.to_owned();
        };
        let Ok(a) = musicxml::alteration(text(n, alter)) else {
            return format!("{step}?");
        };
        match numbers {
            Some(staff) => staff.degree(i, a, true),
            None => views::pitch_name(i, a),
        }
    };
    let root = if text(n, "root-step").is_empty() {
        text(n, "numeral-root").into()
    } else {
        name("root-step", "root-alter")
    };
    let mut s = format!("{root}{kind}");
    let degree = |d| {
        let value = text(d, "degree-value");
        let alter = musicxml::alteration(text(d, "degree-alter")).unwrap_or(0);
        match (text(d, "degree-type"), alter) {
            ("subtract", _) => format!("no{value}"),
            ("add", 0) => format!("add{value}"),
            _ => format!("{}{value}", views::accidental_text(alter)),
        }
    };
    let degrees = children(n, "degree").filter(|&d| !musicxml::hidden(d));
    let degrees: Vec<_> = degrees.map(degree).collect();
    if !degrees.is_empty() {
        s.push_str(&format!("({})", degrees.join(",")));
    }
    if !text(n, "bass-step").is_empty() {
        s.push('/');
        s.push_str(&name("bass-step", "bass-alter"));
    }
    s
}

// Spell dynamics with music glyphs, and set any added text as words.
pub fn dynamics(e: Node) -> (&'static str, String) {
    let mut kind = "dynamics";
    let parts = e.children().filter(Node::is_element).map(|d| {
        if d.has_tag_name("other-dynamics") {
            kind = "words";
            return plain(d.text().unwrap_or("")).trim().to_owned();
        }
        let glyph = |c| {
            let i = "pmfrszn".find(c).map(|i| 0xe520 + i as u32);
            i.and_then(char::from_u32).unwrap_or(c)
        };
        d.tag_name().name().chars().map(glyph).collect()
    });
    let parts: Vec<_> = parts.collect();
    (kind, parts.join(" "))
}

pub fn read(n: Node, b: &mut Bar, staff: usize, time: u32, frames: &mut Vec<(String, Vec<i16>)>) {
    let mark = |kind: &str, s: String, below| Mark::new(staff, time, kind, s, below);
    if n.has_tag_name("figured-bass") {
        let sign = |s| match s {
            "sharp" => "♯",
            "flat" => "♭",
            "natural" => "♮",
            "slash" => "/",
            "backslash" => "\\",
            "cross" => "+",
            "double-sharp" => "𝄪",
            "flat-flat" => "𝄫",
            _ => s,
        };
        let figure = |f| {
            let [prefix, number, suffix] =
                ["prefix", "figure-number", "suffix"].map(|t| text(f, t));
            let held = children(f, "extend").any(|e| e.attribute("type") != Some("stop"));
            let line = if held { " —" } else { "" };
            format!("{}{number}{}{line}", sign(prefix), sign(suffix))
        };
        let stack: Vec<_> = children(n, "figure").map(figure).collect();
        b.marks.push(mark("figures", stack.join("\n"), true));
        return;
    }
    if n.has_tag_name("harmony") {
        let name = harmony(n, None);
        if let Some(count @ 2..=12) = parsed::<usize>(n, "frame-strings") {
            let mut frets = vec![-1; count];
            for h in n.descendants().filter(|a| a.has_tag_name("frame-note")) {
                let string = parsed::<usize>(h, "string").and_then(|k| count.checked_sub(k));
                if let Some(fret) = string.and_then(|i| frets.get_mut(i)) {
                    *fret = parsed(h, "fret").unwrap_or(-1);
                }
            }
            let frame = (name.clone(), frets);
            if !frames.contains(&frame) {
                frames.push(frame);
            }
        }
        let mut comments = n.children().filter(|c| c.is_comment());
        let label = comments.find_map(|c| c.text()?.strip_prefix("ss-nashville "));
        let kind = match n.attribute("type") {
            Some("implied") => "implied",
            _ => "harmony",
        };
        // An explicit Nashville label overrides both views.
        let nashville = label.is_none().then(|| harmony(n, Some(b.staves[staff])));
        b.marks.push(Mark {
            nashville,
            ..mark(kind, label.map_or(name, str::to_owned), false)
        });
        return;
    }
    let mut words = String::new();
    let (mut ink, mut enclosed, mut round) = (None, false, false);
    for e in children(n, "direction-type").flat_map(|e| e.children().filter(Node::is_element)) {
        let mut kind = e.tag_name().name();
        let mut line = LineEnd::default();
        let ty = e.attribute("type").unwrap_or("");
        let low = matches!(kind, "pedal" | "wedge" | "dynamics");
        let below = n.attribute("placement").map_or(low, |p| p == "below");
        let s = match kind {
            "words" => {
                let ring = e.attribute("enclosure").unwrap_or("none");
                enclosed |= !matches!(ring, "none" | "underline");
                round |= matches!(ring, "circle" | "oval" | "ellipse");
                ink = ink.or(musicxml::color(e));
                words.push(styled(e, false));
                words.push_str(e.text().unwrap_or(""));
                continue;
            }
            "rehearsal" => {
                if e.attribute("enclosure") == Some("none") {
                    kind = "words";
                }
                format!("{}{}", styled(e, true), plain(e.text().unwrap_or("")))
            }
            // List the pedals from left to right, each up, centered or down.
            "harp-pedals" => {
                let place = |step| {
                    let mut pedals = children(e, "pedal-tuning");
                    let pedal = pedals.find(|p| text(*p, "pedal-step") == step);
                    match pedal.map_or("", |p| text(p, "pedal-alter")) {
                        "" | "0" => '-',
                        s if s.starts_with('-') => '^',
                        _ => 'v',
                    }
                };
                let steps = ["D", "C", "B", "E", "F", "G", "A"];
                steps.map(place).iter().collect()
            }
            "coda" | "segno" => String::new(),
            "damp" => "\u{e638}".into(),
            "damp-all" => "\u{e639}".into(),
            "eyeglasses" => "\u{ec62}".into(),
            "symbol" | "other-direction" => other(e),
            "string-mute" if ty == "off" => "senza sord.".into(),
            "string-mute" => "con sord.".into(),
            "scordatura" => scordatura(e),
            "percussion" => percussion(e),
            "staff-divide" => match ty {
                "up" => "↗",
                "down" => "↘",
                _ => "↗↘",
            }
            .into(),
            "accordion-registration" => {
                let middle = text(e, "accordion-middle").parse().unwrap_or(0_u8).min(3);
                let has = |tag| u8::from(children(e, tag).next().is_some());
                kind = "accordion";
                format!("{}{middle}{}", has("accordion-high"), has("accordion-low"))
            }
            // The leading and second voices of the Viennese school.
            "principal-voice" => {
                line.number = 192 | musicxml::number(e);
                line.hook = true;
                kind = "line";
                match (ty, e.attribute("symbol")) {
                    ("stop", _) => "stop",
                    (_, Some("Hauptstimme")) => "H",
                    (_, Some("Nebenstimme")) => "N",
                    _ => "",
                }
                .into()
            }
            "metronome" => tempo(e),
            "dynamics" => {
                let (role, s) = dynamics(e);
                kind = role;
                s
            }
            "dashes" | "bracket" if matches!(ty, "start" | "stop") => {
                let (usual, group) = match kind {
                    "dashes" => (Stroke::Dashed, 0),
                    _ => (Stroke::Solid, 128),
                };
                line.number = musicxml::number(e) | group;
                line.stroke = Some(musicxml::stroke(e, usual));
                line.hook = !matches!(e.attribute("line-end"), None | Some("none"));
                kind = "line";
                // A line starts with the words before it, which may be a direction of their own.
                let mut words = plain(&std::mem::take(&mut words));
                let own = |m: &mut Mark| {
                    (&*m.kind, m.staff, m.time, m.below) == ("words", staff, time, below)
                };
                if words.is_empty()
                    && ty == "start"
                    && line.number < 128
                    && let Some(m) = b.marks.pop_if(own)
                {
                    words = m.text;
                }
                let words = words.replace('\n', " ");
                if ty == "stop" { ty.into() } else { words }
            }
            "wedge" | "pedal" if ty == "continue" => continue,
            "wedge" => {
                line.hook = e.attribute("niente") == Some("yes");
                ty.into()
            }
            "pedal" => {
                let ruled = e.attribute("line") == Some("yes");
                let sign = e.attribute("sign").map_or(!ruled, |s| s == "yes");
                line.stroke = ruled.then_some(Stroke::Solid);
                line.hook = ruled && !matches!(ty, "discontinue" | "resume");
                line.star = ty == "stop" && !ruled && sign;
                let s = match ty {
                    "stop" | "discontinue" => "stop",
                    "start" | "change" if sign => "\u{e650}",
                    "sostenuto" => "Sost.",
                    _ => "",
                };
                s.into()
            }
            "octave-shift" => {
                let (octaves, down, up) = match e.attribute("size") {
                    Some("15") => (2., "15ma", "15mb"),
                    Some("22") => (3., "22ma", "22mb"),
                    _ => (1., "8va", "8vb"),
                };
                let (shift, label) = match ty {
                    "up" => (-3.5 * octaves, up),
                    "down" => (3.5 * octaves, down),
                    "stop" => (0., "stop"),
                    _ => continue,
                };
                b.octaves.push((staff, time, shift));
                line.stroke = Some(Stroke::Dashed);
                line.hook = true;
                label.into()
            }
            _ => continue,
        };
        if matches!(
            kind,
            "damp"
                | "damp-all"
                | "eyeglasses"
                | "symbol"
                | "other-direction"
                | "string-mute"
                | "scordatura"
                | "percussion"
                | "staff-divide"
        ) {
            kind = "words";
        }
        if kind == "words" && s.is_empty() {
            continue;
        }
        let mark = mark(kind, s, below);
        b.marks.push(Mark { line, ..mark });
    }
    if words.contains(|c| style(c).is_none()) {
        let below = n.attribute("placement") == Some("below");
        let kind = if enclosed { "rehearsal" } else { "words" };
        b.marks.push(Mark {
            color: ink,
            round,
            ..mark(kind, plain(&words), below)
        });
    }
}

// Half-space bins keep distant notes from pushing an entire staff apart.
#[derive(Default)]
pub struct Sky(BTreeMap<i32, (f32, f32)>);
impl Sky {
    // A staff holds its place even where it is empty.
    pub fn new(left: f32, right: f32) -> Self {
        let cells = (2. * left).floor() as i32..=(2. * right).ceil() as i32;
        Self(cells.map(|x| (x, (0., 4.))).collect())
    }
    pub fn scale(&mut self, size: f32) {
        for v in self.0.values_mut() {
            *v = (v.0 * size, v.1 * size);
        }
    }
    pub fn include(&mut self, items: &[Item]) {
        for [l, t, r, b] in items.iter().flat_map(Item::pieces) {
            for x in (2. * l).floor() as i32..=(2. * r).ceil() as i32 {
                let v = self.0.entry(x).or_insert((0., 4.));
                v.0 = v.0.min(t);
                v.1 = v.1.max(b);
            }
        }
    }
    pub fn edge(&self, left: f32, right: f32, below: bool) -> f32 {
        let side = if below { 1. } else { -1. };
        side * self
            .0
            .range((2. * left).floor() as i32..=(2. * right.max(left)).ceil() as i32)
            .map(|(_, v)| if below { v.1 } else { -v.0 })
            .fold(if below { 4. } else { 0. }, f32::max)
    }
    pub fn gap(&self, next: &Sky) -> f32 {
        next.0
            .iter()
            .map(|(x, v)| self.0.get(x).map_or(4., |w| w.1) - v.0 + 0.36)
            .fold(5.93, f32::max)
    }
}

// The lines still open, by kind and number, each from its left end.
pub type Lines = BTreeMap<(String, u8), (f32, Mark)>;
impl Page {
    pub(super) fn caption(&mut self, x: f32, y: f32, text: &str, size: f32, role: &'static str) {
        let size = match role {
            "label" | "" => size,
            _ => self.pick(size, size.max(1.85)),
        };
        if text.contains(|c| symbol(c).is_some() || style(c).is_some()) {
            let w = runs(text, size, self.large_print, |_, _| {});
            self.inline(x - w / 2., y, text, size, role);
        } else {
            self.text(x, y, text, size, role);
        }
    }

    // Return the style of the last words.
    fn inline(
        &mut self,
        x: f32,
        y: f32,
        s: &str,
        size: f32,
        mut role: &'static str,
    ) -> &'static str {
        runs(s, size, self.large_print, |offset, run| match run {
            Run::Words(words) => self.text(x + offset, y, words, size, role),
            Run::Style(style) => role = style,
            Run::Sign(code, scale) => {
                let raised = code < 0xeca0 && !(0xe520..0xe700).contains(&code);
                let baseline = if raised { y - scale } else { y };
                self.glyph(x + offset, baseline, code, scale, "");
            }
        });
        role
    }

    pub(super) fn directions(
        &mut self,
        sky: &mut Sky,
        mut marks: Vec<(f32, &Mark)>,
        open: &mut Lines,
        left: f32,
        right: f32,
    ) {
        for (x, m) in open.values_mut() {
            *x = left;
            m.line.hook = false;
            if !matches!(m.kind.as_str(), "wedge" | "octave-shift") {
                m.text.clear();
            }
        }
        // Set chord names on one baseline before stacking tempo and rehearsal marks.
        marks.sort_by_key(|(_, m)| !matches!(m.kind.as_str(), "harmony" | "implied" | "effect"));
        let harmony_y = sky.edge(left, right, false) - 0.66;
        let mut spans = vec![];
        for (cx, m) in marks {
            let s = &m.text;
            let start = self.items.len();
            let w = match m.kind.as_str() {
                "dynamics" => runs(s, 1.53, self.large_print, |_, _| {}),
                _ => m.width(self.pick(1.75, 1.85), self.large_print).max(2.),
            };
            // Words begin at their beat. Other marks are centered on it.
            let words = matches!(m.kind.as_str(), "words" | "metronome");
            let cx = if words { cx + w / 2. - 0.79 } else { cx };
            let x = cx.min(right - w / 2.).max(left + w / 2.);
            let below = match m.kind.as_str() {
                "dynamics" if self.large_print => true,
                "fingering" if self.large_print => false,
                _ => m.below,
            };
            let size: f32 = match m.kind.as_str() {
                "fingering" => 1.52,
                "effect" => 1.85,
                "words" | "metronome" | "rehearsal" => self.pick(1.65, 1.85),
                _ => 0.,
            };
            // Tall letters under the staff hang by their own height.
            let drop = (size + 0.02).max(1.62);
            let y = sky.edge(x - w / 2., x + w / 2., below) + if below { drop } else { -0.91 };
            match m.kind.as_str() {
                "figures" => {
                    for (i, line) in s.lines().enumerate() {
                        let y = y + i as f32 * self.pick(2.18, 2.9);
                        self.caption(cx, y, line, 1.69, "figures");
                    }
                }
                "wind" => self.caption(cx, y, s, 1.38, "wind"),
                "name" => self.caption(cx, y, s, 1.38, "name"),
                "harmony" => self.caption(x, harmony_y, s, 1.72, "harm"),
                "implied" => self.caption(x, harmony_y, s, 1.72, "harm implied"),
                "effect" => self.caption(x, y, s, size, "technique"),
                "fingering" => self.caption(x, y, s, size, "fing"),
                "wedge" | "pedal" | "octave-shift" | "line" | "trill" => {
                    let key = (m.kind.clone(), m.line.number);
                    let mut next = m.clone();
                    if let Some((from, last)) = open.remove(&key) {
                        // A pedal sign and a line that start together are one mark.
                        if m.kind == "pedal" && from == cx && s != "stop" {
                            next.text = last.text + s;
                        } else {
                            spans.push((from, last, cx, m.line));
                        }
                    }
                    if s != "stop" {
                        open.insert(key, (cx, next));
                    }
                }
                "segno" => self.glyph(x - 1., y - 0.53, 0xe047, 0.91, ""),
                "coda" => self.glyph(x - 1., y - 0.53, 0xe048, 0.91, ""),
                // A ring in three parts, with a dot for each rank of reeds.
                "accordion" => {
                    let y = y - 1.5;
                    self.ring(x, y, 1.5, 1.5);
                    for h in [-0.5, 0.5] {
                        self.line(x - 1.41, y + h, 2.82, 0., 0.13);
                    }
                    for (ranks, h) in s.chars().zip([-1., 0., 1.]) {
                        let count = ranks.to_digit(10).unwrap_or(0);
                        for k in 0..count {
                            let dx = (k as f32 - (count - 1) as f32 / 2.) * 0.7;
                            self.put(x + dx, y + h, Shape::Dot);
                        }
                    }
                }
                "harp-pedals" => {
                    self.line(x - 3., y - 1., 6., 0., 0.13);
                    self.line(x - 0.4, y - 2., 0., 2., 0.13);
                    for (i, place) in s.chars().enumerate() {
                        let x = x - 2.6 + 0.8 * i as f32 + if i > 2 { 0.6 } else { 0. };
                        let top = match place {
                            '^' => 2.,
                            '-' => 1.5,
                            _ => 1.,
                        };
                        self.line(x, y - top, 0., 1., 0.25);
                    }
                }
                "words" | "metronome" | "rehearsal" => {
                    let room = (right - left).max(1.);
                    let lines = spacing::wrap(s, size, room, self.large_print);
                    let step = size * 0.9;
                    let boxed = m.kind == "rehearsal";
                    let rise = lines.len().saturating_sub(1) as f32 * step;
                    let mut y = if boxed { y - 0.43 } else { y };
                    y += if below { size } else { -rise };
                    let mut role = "";
                    for line in lines {
                        let width = runs(&line, size, self.large_print, |_, _| {});
                        let scale = (room / width).min(1.);
                        let start = (cx - width * scale / 2.)
                            .min(right - width * scale)
                            .max(left);
                        if boxed {
                            let (left, top) = (start - 0.51, y - size - 0.092);
                            let (width, height) = (width * scale + 1., size + 0.9);
                            if m.round {
                                let middle = (left + width / 2., top + height / 2.);
                                let wide = (width * 0.6).max(height / 2.);
                                self.ring(middle.0, middle.1, wide, height / 2.);
                                role = self.inline(start, y, &line, size * scale, role);
                                y += step;
                                continue;
                            }
                            for (x, y, dx, dy) in [
                                (left, top, width, 0.),
                                (left, top + height, width, 0.),
                                (left, top, 0., height),
                                (left + width, top, 0., height),
                            ] {
                                self.line(x, y, dx, dy, 0.13);
                            }
                        }
                        role = self.inline(start, y, &line, size * scale, role);
                        y += step;
                    }
                }
                "dynamics" => {
                    self.inline(x - w / 2., y, s, 1.53, "");
                }
                // A delayed ornament stands between two notes.
                _ => self.label(x, y, s, 2.5),
            }
            for item in &mut self.items[start..] {
                if let Shape::Text { color, .. } | Shape::Glyph { color, .. } = &mut item.shape {
                    *color = m.color.or(*color);
                }
            }
            sky.include(&self.items[start..]);
        }
        let open = open.values().cloned();
        spans.extend(open.map(|(x, m)| (x, m, right, LineEnd::default())));
        // Set pedal marks on one baseline below everything else.
        spans.sort_by_key(|s| s.1.kind == "pedal");
        let pedals = || spans.iter().filter(|s| s.1.kind == "pedal");
        let first = pedals().map(|s| s.0).fold(right, f32::min);
        let last = pedals().map(|s| s.2).fold(left, f32::max);
        let mut pedal_y = None;
        for (mut x, m, mut end, stop) in spans {
            let (kind, text, below, line) = (m.kind, m.text, m.below, m.line);
            let wedge = kind == "wedge";
            if end <= x && (wedge || kind == "octave-shift" || text.is_empty()) {
                continue;
            }
            let (pedal, size) = (kind == "pedal", 1.42);
            let width = runs(&text, size, self.large_print, |_, _| {});
            let scale = ((right - left) / width).min(1.);
            if !wedge {
                x = x.min(right - width * scale).max(left);
            }
            let (a, b) = if pedal { (first, last) } else { (x, end) };
            // Words hang below their line.
            let drop = if text.is_empty() { 0.82 } else { 0.9 };
            let y = sky.edge(a, b.max(x + width), below) + if below { drop } else { -0.82 };
            let y = if pedal { *pedal_y.get_or_insert(y) } else { y };
            let start = self.items.len();
            if wedge {
                let grows = text == "crescendo";
                // A circle at the point fades from or to nothing.
                if line.hook || !grows && stop.hook {
                    let at = if grows { x } else { end - 0.6 };
                    self.glyph(at, y + 0.3, 0xe614, 0.6 / font::glyph(0xe614).0, "");
                    if grows { x += 0.6 } else { end = at }
                }
                for h in [-0.35, 0.35] {
                    let a = if grows { 0. } else { h };
                    self.line(x, y + a, end - x, h - 2. * a, 0.13);
                }
            } else {
                self.inline(x, y + 0.5, &text, size * scale, "");
                let a = x + if width > 0. { width * scale + 0.5 } else { 0. };
                let tick = if below { -0.75 } else { 0.75 };
                if line.hook && width == 0. {
                    self.line(a, y, 0., tick, 0.12);
                }
                if stop.hook && end > a {
                    self.line(end, y, 0., tick, 0.12);
                }
                if stop.star {
                    self.inline(end - 1.56, y + 0.5, "\u{e655}", size, "");
                }
                if let Some(stroke) = line.stroke
                    && end > a
                {
                    self.rule(a, y, end - a, 0., 0.12, stroke);
                }
            }
            sky.include(&self.items[start..]);
        }
    }
}
