use super::*;
use roxmltree::Node;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    ops::RangeInclusive,
    str::FromStr,
};

pub(super) fn text<'a>(node: Node<'a, '_>, tag: &str) -> &'a str {
    node.descendants()
        .find(|n| n.has_tag_name(tag))
        .and_then(|n| n.text())
        .unwrap_or("")
        .trim()
}
pub(super) fn parsed<T: FromStr>(node: Node, tag: &str) -> Option<T> {
    text(node, tag).parse().ok()
}
fn attr<T: FromStr>(node: Node, name: &str) -> Option<T> {
    node.attribute(name)?.parse().ok()
}
pub(super) fn has(node: Node, tag: &str) -> bool {
    node.descendants().any(|n| n.has_tag_name(tag))
}
pub(super) fn children<'a, 'input>(
    node: Node<'a, 'input>,
    tag: &str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(move |n| n.has_tag_name(tag))
}
pub(super) fn hidden(node: Node) -> bool {
    node.attribute("print-object") == Some("no")
}
// The elements in a note, but not those in hidden notations.
pub(super) fn visible<'a, 'input>(n: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    n.descendants()
        .filter(|e| e.is_element() && !e.ancestors().any(hidden))
}
// Attributes without a staff number apply to the whole part.
fn applies(node: Node, staff: usize) -> bool {
    attr::<usize>(node, "number").is_none_or(|n| n == staff + 1)
}
fn typed<'a, 'input>(
    n: Node<'a, 'input>,
    tag: &str,
    kind: &str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    visible(n).filter(move |e| e.has_tag_name(tag) && e.attribute("type") == Some(kind))
}
// Whether any of these tags starts and stops here.
pub(super) fn span(n: Node, tags: &[&str]) -> (bool, bool) {
    let at = |end| tags.iter().any(|t| typed(n, t, end).next().is_some());
    (at("start"), at("stop"))
}

// Each step halves the duration. A whole note is zero.
pub(super) fn value(name: &str) -> Option<i8> {
    [
        "maxima", "long", "breve", "whole", "half", "quarter", "eighth", "16th", "32nd", "64th",
        "128th", "256th", "512th", "1024th",
    ]
    .iter()
    .position(|&v| v == name)
    .map(|i| i as i8 - 3)
}

fn inherited<'a>(n: Node<'a, '_>, first: Node<'a, '_>, tag: &str) -> &'a str {
    match text(n, tag) {
        "" => text(first, tag),
        s => s,
    }
}

// A rest alone in its voice fills the bar.
fn fills_bar(rest: Node, onset: u32) -> bool {
    let next = rest
        .next_siblings()
        .skip(1)
        .find(|e| matches!(e.tag_name().name(), "note" | "backup" | "forward"));
    let whole = children(rest, "rest").any(|r| r.attribute("measure") == Some("yes"));
    whole || onset == 0 && next.is_none_or(|e| e.has_tag_name("backup"))
}

fn tuplet_ratio(n: Node) -> f64 {
    let count = |tag| positive(text(n, tag)).unwrap_or(1.);
    count("normal-notes") / count("actual-notes")
}

// The note value and its dots.
fn note_value(n: Node, chord: &Chord) -> Result<(i8, usize), String> {
    let (first, rest) = (chord.first, has(chord.first, "rest"));
    let value = match inherited(n, first, "type") {
        "" if rest && fills_bar(first, chord.onset) => 0,
        "" if chord.duration > 0. => {
            let quarters = chord.duration / tuplet_ratio(first);
            let value = (1.999 - quarters.log2()).ceil().clamp(-3., 10.);
            let filled = quarters * 2_f64.powf(value - 2.);
            let dots = usize::from(filled > 1.4) + usize::from(filled > 1.7);
            return Ok((value as i8, dots));
        }
        "" if has(first, "grace") => 3,
        "" if rest => 0,
        name => value(name).ok_or_else(|| format!("unsupported note value '{name}'"))?,
    };
    Ok((value, children(first, "dot").count()))
}

// Numbered notation encodes octave dots in the lyric color.
fn octave_dots(lyric: Node) -> i8 {
    let named = lyric.attribute("name") == Some("note numbers");
    let color = lyric.attribute("color").filter(|_| named).unwrap_or("");
    let code = u16::from_str_radix(color.trim_start_matches("#00"), 16);
    match code.unwrap_or(0).to_be_bytes() {
        [1, n @ 1..=4] => n as i8,
        [2, n @ 1..=4] => -(n as i8),
        _ => 0,
    }
}

pub(super) fn number(n: Node) -> u8 {
    attr(n, "number").unwrap_or(1)
}

fn side(n: Node) -> Option<f32> {
    match n.attribute("placement").or(n.attribute("orientation")) {
        Some("above" | "over") => Some(-1.),
        Some("below" | "under") => Some(1.),
        _ => None,
    }
}

pub(super) fn stroke(n: Node, default: Stroke) -> Stroke {
    match n.attribute("line-type") {
        Some("dashed" | "dotted") => Stroke::Dashed,
        Some("wavy") => Stroke::Wave,
        Some("solid") => Stroke::Solid,
        _ => default,
    }
}

pub(super) fn color(n: Node) -> Option<u32> {
    let s = n.attribute("color")?.strip_prefix('#')?;
    let rgb = u32::from_str_radix(s.get(s.len().checked_sub(6)?..)?, 16);
    rgb.ok().filter(|&c| c != 0)
}

fn beams(n: Node) -> [Beam; 8] {
    let mut levels = [Beam::None; 8];
    for beam in children(n, "beam") {
        if let Some(level) = levels.get_mut(usize::from(number(beam)).wrapping_sub(1)) {
            *level = match text(beam, "beam") {
                "begin" => Beam::Begin,
                "continue" => Beam::Continue,
                "end" => Beam::End,
                "forward hook" => Beam::Forward,
                "backward hook" => Beam::Backward,
                _ => Beam::None,
            };
        }
    }
    levels
}

// Ignore invalid rest positions. Invalid pitches still fail to parse.
fn rest_position(n: Node) -> Option<f32> {
    let rest = children(n, "rest").next()?;
    let step = step_index(text(rest, "display-step")).ok()? as i16;
    let octave = parsed::<u8>(rest, "display-octave").filter(|&o| o <= 9)?;
    Some(f32::from(-7 * i16::from(octave) - step) / 2.)
}

// Articulations, ornaments and techniques, outward from the note.
#[rustfmt::skip]
const SIGNS: &[(&str, u16)] = &[
    ("staccato", 0xe4a2), ("detached-legato", 0xe4a2), ("staccatissimo", 0xe4a6),
    ("spiccato", 0xe4a6), ("tenuto", 0xe4a4), ("detached-legato", 0xe4a4), ("stress", 0xe4b6),
    ("unstress", 0xe4b7), ("accent", 0xe4a0), ("soft-accent", 0xed40), ("strong-accent", 0xe4ac),
    ("down-bow", 0xe610), ("up-bow", 0xe612), ("trill-mark", 0xe566), ("turn", 0xe567),
    ("mordent", 0xe56d), ("inverted-mordent", 0xe56c), ("inverted-turn", 0xe568),
    ("breath-mark", 0xe4ce), ("caesura", 0xe4d1), ("harmonic", 0xe614), ("open-string", 0xe614),
    ("open", 0xe614), ("stopped", 0xe5e5), ("snap-pizzicato", 0xe631), ("thumb-position", 0xe624),
    ("double-tongue", 0xe5f0), ("triple-tongue", 0xe5f2), ("vertical-turn", 0xe56a),
    ("inverted-vertical-turn", 0xe56b), ("shake", 0xe56e), ("haydn", 0xe56f),
    ("schleifer", 0xe587), ("half-muted", 0xe5e6), ("fingernails", 0xe636), ("golpe", 0xe842),
    ("heel", 0xe661), ("toe", 0xe664), ("fermata", 0xe4c0), ("harmon-mute", 0xe5e8),
    ("scoop", 0xe5d0), ("doit", 0xe5d5), ("falloff", 0xe5d7), ("plop", 0xe5e0),
    ("flip", 0xe5e1), ("smear", 0xe5e2), ("brass-bend", 0xe5e3),
];

#[derive(Clone, Copy)]
struct Chord<'a, 'input> {
    first: Node<'a, 'input>,
    duration: f64,
    onset: u32,
    start: usize,
}

impl Note {
    fn read(n: Node, chord: &Chord, staff: usize, voice: u32) -> Result<Self, String> {
        let first = chord.first;
        let stem = inherited(n, first, "stem");
        let grace = children(first, "grace").next();
        let kind = children(first, "type").next();
        let tuplet = typed(n, "tuplet", "start").next();
        let tuplet = tuplet.map(|e| Tuplet {
            number: number(e),
            text: match (e.attribute("show-number"), text(n, "actual-notes")) {
                (Some("none"), _) => String::new(),
                (Some("both"), s) => format!("{s}:{}", text(n, "normal-notes")),
                (_, s) => s.into(),
            },
            end: None,
            bracket: e.attribute("bracket").map(|s| s == "yes"),
            below: side(e).map(|s| s > 0.),
        });
        let (value, dots) = note_value(n, chord)?;
        Ok(Self {
            id: n.attribute("id").unwrap_or("").into(),
            staff,
            voice,
            time: chord.onset,
            value,
            stem: match stem {
                "up" => Some(true),
                "down" => Some(false),
                _ => None,
            },
            stemless: stem == "none",
            beams: beams(if has(n, "beam") { n } else { first }),
            fan: children(first, "beam").find_map(|e| match e.attribute("fan") {
                Some("accel") => Some(true),
                Some("rit") => Some(false),
                _ => None,
            }),
            dots,
            grace: grace.is_some(),
            cue: has(first, "cue") || kind.is_some_and(|t| t.attribute("size") == Some("cue")),
            grace_slash: grace.is_some_and(|c| c.attribute("slash") == Some("yes")),
            rest_y: rest_position(n),
            tuplet: tuplet.filter(|t| !t.text.is_empty() || t.bracket == Some(true)),
            ..Self::default()
        })
    }

    fn notations(&mut self, n: Node) {
        let signs: Vec<_> = visible(n).collect();
        for &(tag, mut code) in SIGNS {
            let Some(&e) = signs.iter().find(|e| e.has_tag_name(tag)) else {
                continue;
            };
            match tag {
                "fermata" => {
                    code += match e.text() {
                        Some("angled") => 4,
                        Some("square") => 6,
                        _ => 0,
                    };
                    code += u16::from(e.attribute("type") == Some("inverted"));
                }
                "harmon-mute" => {
                    code += match text(e, "harmon-closed") {
                        "half" => 1,
                        "no" => 3,
                        _ => 0,
                    }
                }
                "heel" | "toe" if side(e) == Some(1.) => code += 1,
                // A diamond head already marks where to touch the string.
                "harmonic" if has(e, "touching-pitch") => continue,
                _ => (),
            }
            if !self.marks.iter().any(|m| m.0 == code) {
                self.marks.push((code, side(e)));
            }
        }
        for e in signs {
            match e.tag_name().name() {
                "tremolo" => {
                    self.tremolo = parsed::<u8>(e, "tremolo").unwrap_or(0).min(8);
                    self.tremolo_start = match e.attribute("type") {
                        Some("start") => Some(true),
                        Some("stop") => Some(false),
                        _ => None,
                    };
                }
                "arpeggiate" => {
                    self.arpeggio = Some(match e.attribute("direction") {
                        Some("down") => Arpeggio::Down,
                        Some("up") => Arpeggio::Up,
                        _ => Arpeggio::Wave,
                    })
                }
                "non-arpeggiate" => self.arpeggio = Some(Arpeggio::Bracket),
                "accidental-mark" => {
                    let ornament = |m: &(u16, _)| matches!(m.0, 0xe566..=0xe56d);
                    if let Some(code) = named_accidental(text(e, "accidental-mark"))
                        && let Some(i) = self.marks.iter().rposition(ornament)
                    {
                        self.marks.insert(i + 1, (code, None));
                    }
                }
                _ => (),
            }
        }
    }
}

impl Meter {
    fn read(time: Node) -> Option<Self> {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let mut groups = vec![];
        for beats in children(time, "beats") {
            let unit = beats.next_sibling_element()?.text()?.trim();
            let beats = beats.text()?.replace(' ', "");
            if !digits(unit) || !beats.split('+').all(digits) {
                return None;
            }
            groups.push((beats, unit.to_owned()));
        }
        if let [(beats, unit)] = groups.as_slice() {
            match (time.attribute("symbol"), beats.as_str(), unit.as_str()) {
                (Some("common"), "4", "4") => return Some(Self::Symbol(0xe08a)),
                (Some("cut"), "2", "2") => return Some(Self::Symbol(0xe08b)),
                _ => (),
            }
        }
        (!groups.is_empty()).then_some(Self::Numbers(groups))
    }
}

// A MusicXML backup can move the next voice behind a change.
fn latest<T: Copy>(changes: &[(usize, u32, T)], staff: usize, time: u32) -> Option<T> {
    let past = changes.iter().filter(|c| c.0 == staff && c.1 <= time);
    past.max_by_key(|c| c.1).map(|c| c.2)
}

impl Bar {
    pub fn mark(&mut self, staff: usize, time: u32, kind: &str, text: &str, below: bool) {
        self.marks
            .push(Mark::new(staff, time, kind, text.into(), below));
    }

    pub fn staff_at(&self, staff: usize, time: u32) -> Staff {
        latest(&self.clefs, staff, time).unwrap_or(self.staves[staff])
    }

    // Voices follow one another in the file, so place pitches and accidentals in
    // time order once the bar is complete. Drop curves with only one end.
    fn settle(&mut self, pairs: &BTreeMap<u32, bool>) {
        let link = |(id, _): Link| Some((id, *pairs.get(&id)?));
        let mut state = BTreeMap::new();
        let mut notes = std::mem::take(&mut self.notes);
        let mut order: Vec<_> = notes.iter_mut().collect();
        order.sort_by_key(|n| (n.time, !n.grace));
        for n in order {
            let staff = self.staff_at(n.staff, n.time);
            let top = f32::from(staff.top_pitch()) / 2.;
            n.rest_y = n.rest_y.map(|y| y + top);
            for h in &mut n.heads {
                if let Some(p) = h.pitch {
                    h.y += top + latest(&self.octaves, n.staff, n.time).unwrap_or(0.);
                    // A tied accidental lasts only as long as the tie.
                    if h.tie.1.is_none() || h.accidental.is_some() {
                        let old = state.insert((n.staff, p.position()), p.alter);
                        if old.unwrap_or(staff.alter(p.step)) != p.alter {
                            h.accidental.get_or_insert(accidental(p.alter));
                        }
                    }
                }
                h.tie = (h.tie.0.and_then(link), h.tie.1.and_then(link));
            }
            n.spans.retain_mut(|s| {
                link(s.link).is_some_and(|l| {
                    s.link = l;
                    !(s.glissando && l.1)
                })
            });
        }
        self.notes = notes;
    }

    fn barline(&mut self, n: Node) {
        for e in n.children().filter(Node::is_element) {
            match e.tag_name().name() {
                "repeat" if e.attribute("direction") == Some("forward") => self.repeat = true,
                "repeat" => {
                    self.end = "repeat".into();
                    if let Some(times) = e.attribute("times").filter(|s| *s != "2") {
                        self.mark(0, u32::MAX, "words", &format!("×{times}"), false);
                    }
                }
                "bar-style" if matches!(n.attribute("location"), None | Some("right")) => {
                    self.end = text(n, "bar-style").into()
                }
                "ending" if e.attribute("type") == Some("start") => {
                    self.ending = e.attribute("number").unwrap_or("").into()
                }
                "ending" => self.stop_ending = true,
                _ => (),
            }
        }
    }
}

// Infer a missing count only when both opening clefs and notes agree.
fn two_staves(part: Node) -> bool {
    let notes = part.descendants().filter(|n| n.has_tag_name("note"));
    let staves: BTreeSet<_> = notes.map(|n| text(n, "staff")).collect();
    children(part, "measure")
        .take(1)
        .flat_map(|m| m.descendants())
        .filter(|n| n.has_tag_name("clef"))
        .map(|n| n.attribute("number"))
        .eq([Some("1"), Some("2")])
        && staves.into_iter().filter(|s| !s.is_empty()).eq(["1", "2"])
}

fn positive(s: &str) -> Option<f64> {
    s.parse().ok().filter(|&n| n > 0. && n <= u32::MAX as f64)
}

#[derive(Clone, Copy, PartialEq)]
enum Curve {
    Tie(i16),
    Slur(u8),
    Glissando(u8),
}

struct End {
    curve: Curve,
    start: bool,
    staff: usize,
    voice: u32,
    at: (usize, u32, bool),
    id: u32,
}

// A fingering or plucking letter in a part with both notation and TAB.
struct Finger<'a, 'input> {
    note: Node<'a, 'input>,
    mark: Node<'a, 'input>,
    staff: usize,
    time: u32,
}

impl Finger<'_, '_> {
    // Whether both mark the same note in the same way.
    fn repeats(&self, other: &Self) -> bool {
        let same = |tag: &str| text(self.note, tag) == text(other.note, tag);
        let alter = |f: &Self| parsed::<f32>(f.note, "alter").unwrap_or(0.);
        let label = |f: &Self| f.mark.text().unwrap_or("").trim().to_owned();
        self.time == other.time
            && has(self.note, "grace") == has(other.note, "grace")
            && same("step")
            && same("octave")
            && alter(self) == alter(other)
            && self.mark.tag_name() == other.mark.tag_name()
            && label(self) == label(other)
    }
}

// Cursor and staff state for one part. Chords reset at each bar.
struct Part<'a, 'input> {
    log: Option<&'a mut Vec<String>>, // none in strict mode
    number: usize,
    offset: usize,
    staves: Vec<Staff>,
    strings: u8,
    drums: BTreeMap<&'a str, u8>,
    styles: Vec<(u8, bool)>,
    octaves: Vec<f32>,
    voices: BTreeMap<&'a str, u32>,
    divisions: f64,
    time: f64,
    figures: f64,
    lead: Option<Chord<'a, 'input>>,
    bar: usize,
    open: Vec<End>,
    pairs: BTreeMap<u32, bool>,
    fingers: Vec<Finger<'a, 'input>>,
}

impl<'a, 'input> Part<'a, 'input> {
    fn new(
        number: usize,
        part: Node<'a, 'input>,
        name: Option<Node<'a, 'input>>,
        offset: usize,
        count: usize,
        log: Option<&'a mut Vec<String>>,
    ) -> Self {
        let staff = Staff {
            clef: 0xe050,
            pitch: 32,
            lines: 5,
            line: 2,
            size: 1.,
            ..Staff::default()
        };
        let mut staves = vec![staff; count];
        staves[0].grand = count == 2;
        // Some seven-string exports still declare six lines. Honor every written position.
        let strings = part
            .descendants()
            .filter(|n| n.has_tag_name("string"))
            .filter_map(|n| n.text()?.trim().parse::<u8>().ok())
            .max();
        let drums = name
            .into_iter()
            .flat_map(|n| n.descendants())
            .filter(|n| n.has_tag_name("midi-instrument"))
            .filter_map(|d| {
                let key = parsed::<u8>(d, "midi-unpitched")?.checked_sub(1)?;
                Some((d.attribute("id")?, key))
            })
            .collect();
        Self {
            log,
            number,
            offset,
            staves,
            strings: strings.unwrap_or(0).min(12),
            drums,
            styles: vec![(0, false); count],
            octaves: vec![0.; count],
            voices: BTreeMap::new(),
            divisions: 1.,
            time: 0.,
            figures: 0.,
            lead: None,
            bar: 0,
            open: vec![],
            pairs: BTreeMap::new(),
            fingers: vec![],
        }
    }

    // Log a defect to repair, or fail in strict mode.
    fn repair(&mut self, defect: &str) -> Result<(), String> {
        let log = self.log.as_deref_mut().ok_or(defect)?;
        if log.len() < 16 {
            log.push(format!(
                "part {}, measure {}: {defect}",
                self.number, self.bar
            ));
        }
        Ok(())
    }

    // Match the ends of a curve, preferring its own staff and voice.
    // A voice can list the stop before another voice lists the start.
    fn join(&mut self, end: End) -> Link {
        let End { curve, start, .. } = end;
        // A tie never joins two heads of one chord.
        let ordered = |o: &End| match o.at.cmp(&end.at) {
            Ordering::Less => !start,
            Ordering::Equal => !start && !matches!(curve, Curve::Tie(_)),
            Ordering::Greater => start,
        };
        let other = (0..self.open.len())
            .filter(|&i| self.open[i].curve == curve && self.open[i].start != start)
            .filter(|&i| ordered(&self.open[i]))
            .max_by_key(|&i| {
                let o = &self.open[i];
                (o.staff == end.staff, o.voice == end.voice, o.at)
            });
        if let Some(i) = other {
            let o = self.open.swap_remove(i);
            self.pairs.insert(o.id, o.staff != end.staff);
            return (o.id, false);
        }
        let id = end.id;
        self.open.retain(|o| {
            !(start && o.start && o.curve == curve && (o.staff, o.voice) == (end.staff, end.voice))
        });
        self.open.push(end);
        (id, false)
    }

    // Draw the bar's fingerings once the notation and the TAB are read. A TAB fingering that
    // repeats one on the notation is left out.
    fn fingerings(&mut self, b: &mut Bar) {
        let fingers = std::mem::take(&mut self.fingers);
        let tab = |b: &Bar, f: &Finger| b.staff_at(f.staff, f.time).strings > 0;
        for f in &fingers {
            if !tab(b, f) || !fingers.iter().any(|o| !tab(b, o) && f.repeats(o)) {
                tab::finger(f.mark, b, f.staff, f.time);
            }
        }
    }

    // Carry the staves into a bar.
    fn enter(&self, b: &mut Bar) {
        b.staves.extend(&self.staves);
        let octaves = self.octaves.iter().zip(self.offset..);
        b.octaves.extend(octaves.map(|(&y, staff)| (staff, 0, y)));
    }

    fn measure(
        &mut self,
        m: Node<'a, 'input>,
        b: &mut Bar,
        frames: &mut Vec<(String, Vec<i16>)>,
    ) -> Result<(), String> {
        self.time = 0.;
        self.figures = 0.;
        self.lead = None;
        self.bar += 1;
        // A stop waits for its start within one bar. A tie reaches at most the next bar.
        self.open
            .retain(|o| o.start && (!matches!(o.curve, Curve::Tie(_)) || o.at.0 + 1 == self.bar));
        self.enter(b);
        for n in m.children().filter(Node::is_element) {
            let dt = self.duration(n)?;
            if !dt.is_finite() {
                return Err("duration out of range".into());
            }
            match n.tag_name().name() {
                "attributes" => self.attributes(n, b)?,
                "backup" => {
                    self.lead = None;
                    self.time = (self.time - dt).max(0.);
                }
                "forward" => {
                    self.lead = None;
                    self.advance(b, dt);
                }
                "barline" if self.offset == 0 => b.barline(n),
                "direction" | "harmony" | "figured-bass" if !hidden(n) => {
                    let staff = parsed::<usize>(n, "staff").unwrap_or(1);
                    let j = staff.clamp(1, self.staves.len()) - 1;
                    let delay = if n.has_tag_name("figured-bass") {
                        self.figures += dt;
                        self.figures - dt
                    } else {
                        parsed::<f64>(n, "offset").unwrap_or(0.) / self.divisions
                    };
                    let at = ticks(self.time + delay);
                    marks::read(n, b, self.offset + j, at, frames);
                }
                "note" => {
                    // A note that fails keeps its time, and prints as a rest if only its head failed.
                    if let Err(defect) = self.note(n, b, dt) {
                        self.repair(&defect)?;
                    }
                }
                _ => (),
            }
        }
        b.styles.extend(&self.styles);
        for (j, octave) in self.octaves.iter_mut().enumerate() {
            *octave = latest(&b.octaves, self.offset + j, u32::MAX).unwrap_or(0.);
        }
        // Print a two-bar repeat sign only in its first bar.
        for (repeat, _) in self.styles.iter_mut().filter(|s| s.0 > 1) {
            *repeat ^= 1;
        }
        Ok(())
    }

    fn advance(&mut self, b: &mut Bar, dt: f64) {
        self.time += dt;
        b.duration = b.duration.max(ticks(self.time));
    }

    // Recovery takes a missing duration from the written note value.
    fn duration(&mut self, n: Node) -> Result<f64, String> {
        let written = text(n, "duration");
        if self.log.is_some()
            && n.has_tag_name("note")
            && written.parse::<f64>().is_err()
            && !has(n, "grace")
            && !has(n, "chord")
            && let Some(v) = value(text(n, "type"))
        {
            self.repair("missing duration")?;
            let dots = 2. - 0.5_f64.powi(children(n, "dot").count() as i32);
            return Ok(2_f64.powi(2 - i32::from(v)) * dots * tuplet_ratio(n));
        }
        Ok(positive(written).unwrap_or(0.) / self.divisions)
    }

    fn attributes(&mut self, n: Node, b: &mut Bar) -> Result<(), String> {
        let now = ticks(self.time);
        b.rests = parsed(n, "multiple-rest").unwrap_or(b.rests);
        self.divisions = positive(text(n, "divisions")).unwrap_or(self.divisions);
        for key in children(n, "key") {
            let mut custom = [None; 7];
            for step in children(key, "key-step") {
                let alter = step
                    .next_sibling_element()
                    .filter(|e| e.has_tag_name("key-alter"))
                    .and_then(|e| e.text())
                    .ok_or("missing key alteration")?;
                custom[step_index(text(step, "key-step"))?] = Some(alteration(alter.trim())?);
            }
            for (i, s) in self.staves.iter_mut().enumerate() {
                if applies(key, i) {
                    s.hide_key = hidden(key);
                    s.key = parsed::<i8>(key, "fifths").unwrap_or(0).clamp(-7, 7);
                    s.minor = text(key, "mode") == "minor";
                    s.custom = custom;
                }
            }
        }
        for time in children(n, "time").filter(|&t| !hidden(t)) {
            let Some(meter) = Meter::read(time) else {
                continue;
            };
            let staves = (0..self.staves.len()).filter(|&i| applies(time, i));
            b.meters
                .extend(staves.map(|i| (self.offset + i, meter.clone())));
        }
        for c in children(n, "clef") {
            let j = attr::<usize>(c, "number").unwrap_or(1).wrapping_sub(1);
            let Some(s) = self.staves.get_mut(j) else {
                self.repair("clef on a missing staff")?;
                continue;
            };
            let sign = text(c, "sign");
            let tab = sign == "TAB";
            s.hide_clef = hidden(c) || sign == "none";
            s.strings = if tab { 6.max(self.strings) } else { 0 };
            s.paired = tab && j > 0;
            let line = match sign {
                "F" => 4,
                "C" => 3,
                _ => 2,
            };
            s.line = parsed(c, "line").unwrap_or(line).clamp(1, 5);
            // The code, and the pitch on the clef's line.
            (s.clef, s.pitch) = match (sign, text(c, "clef-octave-change")) {
                ("G", "-2") => (0xe051, 18),
                ("G", "-1") => (0xe052, 25),
                ("G", "1") => (0xe053, 39),
                ("G", "2") => (0xe054, 46),
                ("G" | "none", _) => (0xe050, 32),
                ("F", "-2") => (0xe063, 10),
                ("F", "-1") => (0xe064, 17),
                ("F", "1") => (0xe065, 31),
                ("F", "2") => (0xe066, 38),
                ("F", _) => (0xe062, 24),
                ("C", "-1") => (0xe05d, 21),
                ("C", _) => (0xe05c, 28),
                ("percussion", _) => (0xe069, 32),
                ("TAB", _) => (0xe06d, 32),
                _ => return Err("unsupported clef".into()),
            };
            if now > 0 {
                // The bar keeps the strings it opened with.
                let i = self.offset + j;
                let strings = s.strings.max(b.staves[i].strings);
                b.clefs.push((i, now, Staff { strings, ..*s }));
            }
        }
        for d in n
            .children()
            .filter(|d| matches!(d.tag_name().name(), "staff-details" | "measure-style"))
        {
            for (i, s) in self.staves.iter_mut().enumerate() {
                if !applies(d, i) {
                    continue;
                }
                match parsed::<u8>(d, "staff-lines") {
                    Some(lines) if s.strings > 0 => {
                        s.strings = lines.clamp(2, 12).max(self.strings);
                        s.clef = if lines <= 4 { 0xe06e } else { 0xe06d };
                    }
                    Some(lines) => s.lines = lines.clamp(1, 12),
                    None => (),
                }
                if let Some(size) = parsed::<f32>(d, "staff-size") {
                    s.size = (size / 100.).clamp(0.5, 1.);
                }
                for style in d.children() {
                    let on = style.attribute("type") == Some("start");
                    match style.tag_name().name() {
                        "measure-repeat" if on => {
                            self.styles[i].0 = parsed(d, "measure-repeat").unwrap_or(1).clamp(1, 2)
                        }
                        "measure-repeat" => self.styles[i].0 = 0,
                        "slash" => self.styles[i].1 = on,
                        _ => (),
                    }
                }
            }
        }
        if self.staves.iter().any(|s| s.strings > 0) {
            self.staves[0].grand = false;
        }
        if now == 0 {
            // Keep the opening clef of a staff that another voice has already changed.
            for (i, s) in self.staves.iter().enumerate() {
                if b.clefs.iter().all(|c| c.0 != self.offset + i) {
                    b.staves[self.offset + i] = *s;
                }
            }
        }
        Ok(())
    }

    fn note(&mut self, n: Node<'a, 'input>, b: &mut Bar, dt: f64) -> Result<(), String> {
        self.figures = 0.;
        let follows = has(n, "chord");
        if follows && self.lead.is_none() {
            self.repair("chord note without a main note")?;
        }
        // Hidden heads still set the onset and advance the cursor.
        let chord = self.lead.filter(|_| follows).unwrap_or(Chord {
            first: n,
            duration: dt,
            onset: ticks(self.time),
            start: b.notes.len(),
        });
        self.lead = Some(chord);
        if chord.first == n {
            self.advance(b, dt);
        }
        if hidden(n) {
            return Ok(());
        }
        let mut j = parsed::<usize>(n, "staff").unwrap_or(1).wrapping_sub(1);
        if j >= self.staves.len() {
            self.repair("note on a missing staff")?;
            j = self.staves.len() - 1;
        }
        let (repeat, slash) = self.styles[j];
        if repeat != 0 {
            return Ok(());
        }
        let index = self.offset + j;
        let onset = chord.onset;
        let staff = b.staff_at(index, onset);
        let tabs = self.staves.iter().filter(|s| s.strings > 0).count();
        let paired = tabs > 0 && tabs < self.staves.len();
        tab::effects(n, b, index, onset, paired);
        if paired {
            let marks = visible(n).filter(|e| matches!(e.tag_name().name(), "fingering" | "pluck"));
            self.fingers.extend(marks.map(|mark| Finger {
                note: n,
                mark,
                staff: index,
                time: onset,
            }));
        }
        for d in visible(n).filter(|e| e.has_tag_name("dynamics")) {
            let (kind, label) = marks::dynamics(d);
            let below = d.attribute("placement") != Some("above");
            b.mark(index, onset, kind, &label, below);
        }
        let id = match inherited(n, chord.first, "voice") {
            "" => "1",
            id => id,
        };
        // Number voices across all parts.
        let next = (self.offset << 16 | self.voices.len()) as u32;
        let voice = *self.voices.entry(id).or_insert(next);
        let same = |a: &Note| a.staff == index && a.voice == voice;
        let at = match b.notes[chord.start..].iter().position(same) {
            Some(i) => chord.start + i,
            None => {
                b.notes.push(Note::read(n, &chord, index, voice)?);
                b.notes.len() - 1
            }
        };
        let after = ticks(self.time).max(onset);
        for (tag, turn) in [
            ("delayed-turn", "\u{e567}"),
            ("delayed-inverted-turn", "\u{e568}"),
        ] {
            if visible(n).any(|e| e.has_tag_name(tag)) {
                b.mark(index, onset.midpoint(after), "ornament", turn, false);
            }
        }
        for e in typed(n, "tuplet", "stop") {
            let open = |a: &&mut Tuplet| a.number == number(e) && a.end.is_none();
            let mut starts = b.notes.iter_mut().rev().filter(|a| a.voice == voice);
            if let Some(t) = starts.find_map(|a| a.tuplet.as_mut().filter(open)) {
                t.end = Some(onset);
            }
        }
        let note = &mut b.notes[at];
        note.notations(n);
        trills(n, note, &mut b.marks, after);
        if staff.strings > 0 {
            // The fret label already marks a harmonic.
            note.marks.retain(|m| m.0 != 0xe614);
        }
        let at = (self.bar, onset, !note.grace);
        let end = |curve, start, id| End {
            curve,
            start,
            staff: index,
            voice,
            at,
            id,
        };
        // Close curves before opening others with the same number.
        for (kind, start) in [("stop", false), ("start", true)] {
            for e in visible(n).filter(|e| e.attribute("type") == Some(kind)) {
                let curve = match e.tag_name().name() {
                    "slur" => Curve::Slur(number(e)),
                    "glissando" => Curve::Glissando(number(e)),
                    "slide" if staff.strings == 0 => Curve::Glissando(number(e)),
                    _ => continue,
                };
                let wave = e.has_tag_name("glissando");
                let usual = if wave { Stroke::Wave } else { Stroke::Solid };
                note.spans.push(Span {
                    link: self.join(end(curve, start, e.id().get())),
                    start,
                    side: side(e),
                    glissando: !e.has_tag_name("slur"),
                    stroke: stroke(e, usual),
                });
            }
        }
        for l in children(n, "lyric") {
            let verse = attr::<usize>(l, "number").unwrap_or(note.lyrics.len() + 1);
            // An elision joins two syllables under one note.
            let parts = l.children().filter_map(|c| match c.tag_name().name() {
                "text" => c.text(),
                "elision" => Some(c.text().unwrap_or(" ")),
                _ => None,
            });
            let s = parts.collect::<String>().trim().to_owned();
            let syllabic = children(l, "syllabic").last().and_then(|c| c.text());
            let extend = children(l, "extend").next();
            note.lyrics.push(Lyric {
                verse: verse.clamp(1, 64) - 1,
                hyphen: !s.is_empty() && matches!(syllabic, Some("begin" | "middle")),
                text: s,
                dots: octave_dots(l),
                extend: extend.and_then(|e| match e.attribute("type") {
                    None | Some("start") => Some(true),
                    Some("stop") => Some(false),
                    _ => None,
                }),
            });
        }
        let mut h = if has(n, "rest") {
            return Ok(());
        } else if staff.strings > 0 {
            tab::fret(n, staff)?
        } else if has(n, "unpitched") {
            let instrument = children(n, "instrument").next();
            let key = instrument.and_then(|c| self.drums.get(c.attribute("id")?));
            let mut h = tab::unpitched(n, key.copied());
            if staff.lines != 5 {
                h.y = (h.y - 2. + staff.height() / 2.).clamp(0., staff.height());
            }
            h
        } else {
            self.head(n)?
        };
        // Strings share the tie numbering below every pitch.
        let (place, tags): (_, &[_]) = match h.pitch {
            Some(p) if has(n, "tied") => (p.position(), &["tied"]),
            Some(p) => (p.position(), &["tie"]),
            None => (
                -100 - (h.y * 2.) as i16,
                &["tied", "tie", "hammer-on", "pull-off"],
            ),
        };
        let (start, stop) = span(n, tags);
        let id = n.id().get();
        let mut tie = |start| self.join(end(Curve::Tie(place), start, id));
        h.tie.1 = stop.then(|| tie(false));
        h.tie.0 = start.then(|| tie(true));
        h.id = n.attribute("id").unwrap_or("").into();
        let shape = children(n, "notehead").next().unwrap_or(n);
        h.color = color(shape).or(color(n));
        h.parentheses = shape.attribute("parentheses") == Some("yes");
        let tied = |kind| typed(n, "tied", kind).next();
        h.let_ring = tied("let-ring").is_some();
        h.tie_side = tied("start").or(tied("stop")).and_then(side);
        h.symbol = match text(n, "notehead") {
            "none" => Some(NO_HEAD),
            "" if visible(n).any(|e| e.has_tag_name("touching-pitch")) => Some(0xe1b8),
            "x" => Some(0xe0a9),
            "cross" => Some(0xe0af),
            "inverted triangle" => Some(0xe0c7),
            "circle-x" => Some(0xe0b3),
            "diamond" => Some(0xe0db),
            "triangle" => Some(0xe0be),
            "slash" => Some(0xe100),
            "square" => Some(0xe1b2 + u16::from(note.value >= 2)),
            name => views::shape(name, note.value).or(h.symbol),
        };
        if slash {
            h.pitch = None;
            h.y = 2.;
            h.symbol = Some(0xe100);
            h.accidental = None;
        }
        note.heads.push(h);
        Ok(())
    }

    // The clef and key set the final position and accidental once the bar is complete.
    fn head(&mut self, n: Node) -> Result<Head, String> {
        let step = step_index(text(n, "step"))?;
        let written = text(n, "octave");
        let octave = written.parse().unwrap_or(i8::MIN);
        if !(0..=9).contains(&octave) {
            let defect = format!("bad octave '{written}'");
            if !matches!(octave, -1 | 10) {
                return Err(defect);
            }
            self.repair(&defect)?;
        }
        let written = text(n, "alter");
        let alter = match (alteration(written), written.parse::<f32>()) {
            (Err(defect), Ok(near)) if near.is_finite() => {
                self.repair(&format!("{defect} '{written}'"))?;
                (near * 2.).round().clamp(-4., 4.) as i8
            }
            (alter, _) => alter?,
        };
        let pitch = Pitch {
            step,
            octave,
            alter,
        };
        let sign = children(n, "accidental").next().unwrap_or(n);
        let name = text(n, "accidental");
        let mut code = named_accidental(name);
        if code.is_none() && !name.is_empty() {
            self.repair(&format!("unsupported accidental '{name}'"))?;
            code = Some(accidental(alter));
        }
        let asks = |mark| sign.attribute(mark) == Some("yes");
        let enclosure = match (asks("parentheses"), asks("bracket")) {
            (true, _) => Some(0xe26a),
            (_, true) => Some(0xe26c),
            _ => None,
        };
        Ok(Head {
            pitch: Some(pitch),
            y: f32::from(-pitch.position()) / 2.,
            accidental: code,
            enclosure,
            ..Head::default()
        })
    }
}

// Set the trill sign as the label of its wavy line, with any accidental.
fn trills(n: Node, note: &mut Note, marks: &mut Vec<Mark>, after: u32) {
    let waves = visible(n).filter(|e| e.has_tag_name("wavy-line"));
    let mut waves = waves.peekable();
    while let Some(e) = waves.next() {
        let (start, last) = (e.attribute("type") == Some("start"), waves.peek().is_none());
        let mut label = String::new();
        if start && let Some(i) = note.marks.iter().position(|m| m.0 == 0xe566) {
            let signs = note.marks[i + 1..].iter();
            let accidental = |m: &&(u16, _)| (0xe260..=0xe461).contains(&m.0);
            let end = i + signs.take_while(accidental).count();
            let codes = note.marks.drain(i..=end).map(|m| m.0.into());
            label = codes.filter_map(char::from_u32).collect();
        } else if e.attribute("type") == Some("stop") {
            label = "stop".into();
        } else if !start {
            continue;
        }
        let at = if start || !last { note.time } else { after };
        marks.push(Mark {
            line: LineEnd {
                number: number(e),
                stroke: Some(Stroke::Wave),
                ..LineEnd::default()
            },
            dx: if start { 0. } else { -1. },
            ..Mark::new(note.staff, at, "trill", label, side(e) == Some(1.))
        });
    }
}

impl Score {
    pub fn has_tab(&self) -> bool {
        let mut staves = self.bars.iter().flat_map(|b| &b.staves);
        staves.any(|s| s.strings > 0)
    }

    /// Read partwise MusicXML, recording repairs in [`Score::warnings`].
    pub fn parse(xml: &str) -> Result<Self, String> {
        Self::read(xml, true)
    }

    /// Read partwise MusicXML without repairs or schema validation.
    pub fn parse_strict(xml: &str) -> Result<Self, String> {
        Self::read(xml, false)
    }

    fn read(xml: &str, recover: bool) -> Result<Self, String> {
        let mut reader = repair::Reader::default();
        let (doc, mut warnings) = reader.parse(xml, recover)?;
        if xml.contains('\u{fffd}') {
            let defect = "characters in an unknown encoding";
            warnings.push(defect.into());
            if !recover {
                return Err(defect.into());
            }
        }
        let root = doc.root_element();
        if !root.has_tag_name("score-partwise") {
            return Err("expected score-partwise".into());
        }
        let creator = |kinds: &[&str]| {
            let named = |kind: &&str| typed(root, "creator", kind).next()?.text();
            kinds.iter().find_map(named).unwrap_or("").to_owned()
        };
        let page = credits(root);
        let credit = |kind, metadata: String| {
            let lines = page.iter().filter(|c| c.0 == kind).map(|c| &*c.1);
            let lines = lines.collect::<Vec<_>>().join("\n");
            if lines.is_empty() { metadata } else { lines }
        };
        let [work, movement] = ["work-title", "movement-title"].map(|t| text(root, t));
        let title = if work.is_empty() { movement } else { work };
        let printed = page.iter().any(|c| c.1.contains(movement));
        let repeated = printed || movement == title;
        let second = if repeated { "" } else { movement };
        let mut score = Self {
            warnings,
            title: credit("title", title.into()),
            subtitle: credit("subtitle", second.into()),
            composer: credit("composer", creator(&["composer"])),
            lyricist: credit("lyricist", creator(&["lyricist", "poet"])),
            rights: credit("rights", text(root, "rights").into()),
            frames: vec![],
            figure_height: 0.,
            tuning: tuning(root),
            names: vec![],
            short: vec![],
            groups: vec![],
            bars: vec![],
        };
        let mut pairs = BTreeMap::new();
        let mut parts = BTreeMap::new();
        let lengths = children(root, "part").map(|part| children(part, "measure").count());
        let length = lengths.max().unwrap_or(0);
        score.bars.resize_with(length, Bar::default);
        for (p, part) in children(root, "part").enumerate() {
            let offset = score.names.len();
            let count = if recover && !has(part, "staves") && two_staves(part) {
                let warning = format!("part {}: missing staff count", p + 1);
                score.warnings.push(warning);
                2
            } else {
                parsed(part, "staves").unwrap_or(1)
            };
            if !(1..=64 - offset).contains(&count) {
                return Err("invalid staff count".into());
            }
            let id = part.attribute("id");
            let name = root
                .descendants()
                .find(|n| n.has_tag_name("score-part") && n.attribute("id") == id);
            for (labels, tag) in [
                (&mut score.names, "part-name"),
                (&mut score.short, "part-abbreviation"),
            ] {
                labels.resize(offset + count, String::new());
                // Some programs spell out the sign in a name such as B♭ Clarinet.
                let label = name.map_or("", |n| text(n, tag));
                let label = label.replace("accidentalFlat", "♭");
                labels[offset] = label.replace("accidentalSharp", "♯");
            }
            parts.insert(id, offset..=offset + count - 1);
            let paired = offset > 0 && id.is_some_and(|id| id.ends_with("-tab"));
            let log = recover.then_some(&mut score.warnings);
            let mut state = Part::new(p + 1, part, name, offset, count, log);
            for (i, m) in children(part, "measure").enumerate() {
                let b = &mut score.bars[i];
                b.ids.push(match m.attribute("id") {
                    Some(id) => id.into(),
                    None => format!("p{p}m{i}"),
                });
                if p == 0 {
                    let print = |k| children(m, "print").any(|e| e.attribute(k) == Some("yes"));
                    b.new_page = print("new-page");
                    b.new_line = b.new_page || print("new-system");
                    if m.attribute("implicit") != Some("yes") {
                        b.number = m.attribute("number").unwrap_or("").into();
                    }
                }
                state.measure(m, b, &mut score.frames)?;
                state.fingerings(b);
                b.staves[offset].paired |= paired;
            }
            // Leave the bars that a part lacks empty.
            if state.bar < length {
                state.repair("the part ends before the others")?;
                for b in &mut score.bars[state.bar..] {
                    state.enter(b);
                    b.styles.extend(&state.styles);
                }
            }
            pairs.append(&mut state.pairs);
        }
        score.groups = part_groups(root, &parts);
        // End a line that never stops at its own barline.
        let mut lines = BTreeMap::new();
        for (i, b) in score.bars.iter_mut().enumerate() {
            b.settle(&pairs);
            b.marks.sort_by_key(|m| m.time);
            // Some files repeat a tempo mark for every part.
            let mut tempos = BTreeSet::new();
            b.marks.retain(|m| {
                m.kind != "metronome" || tempos.insert((m.staff, m.time, m.text.clone()))
            });
            for m in &b.marks {
                if matches!(m.kind.as_str(), "wedge" | "pedal" | "line" | "trill") {
                    let key = (m.staff, m.kind.clone(), m.line.number);
                    if m.text == "stop" {
                        lines.remove(&key);
                    } else {
                        lines.insert(key, i);
                    }
                }
            }
        }
        for ((staff, kind, number), i) in lines {
            let b = &mut score.bars[i];
            let mut stop = Mark::new(staff, b.duration, &kind, "stop".into(), true);
            stop.line.number = number;
            b.marks.push(stop);
        }
        if score.bars.is_empty() {
            return Err("no measures".into());
        }
        // Text lengths become skyline widths. Refuse pathological inputs before layout.
        let long = |n: Node| n.is_text() && n.text().is_some_and(|s| s.len() > 8192);
        if root.descendants().any(long) {
            return Err("oversized text run".into());
        }
        spacing::prepare(&mut score.bars)?;
        Ok(score)
    }
}

// Pair the text printed on the first page with its role. Unlabeled lines depend on
// their place: the largest centered one is the title.
fn credits<'a>(root: Node<'a, '_>) -> Vec<(&'a str, String)> {
    let mut lines = vec![];
    for c in children(root, "credit").filter(|c| attr(*c, "page").unwrap_or(1) == 1) {
        let runs: Vec<_> = children(c, "credit-words").collect();
        let Some(first) = runs.first() else {
            continue;
        };
        let words: String = runs.iter().filter_map(|w| w.text()).collect();
        let place = first.attribute("justify").or(first.attribute("halign"));
        let size = attr(*first, "font-size").unwrap_or(0_f32);
        let height = attr(*first, "default-y").unwrap_or(f32::MAX);
        let role = match (text(c, "credit-type"), place) {
            ("", Some("center")) => "center",
            ("", Some("right")) => "composer",
            (role, _) => role,
        };
        lines.push((role, size, height, words.trim().to_owned()));
    }
    let titled = lines.iter().any(|l| l.0 == "title");
    // The first of equals wins.
    let centered = (0..lines.len()).rev().filter(|&i| lines[i].0 == "center");
    let largest = centered.max_by(|&a, &b| lines[a].1.total_cmp(&lines[b].1));
    let top = lines.iter().map(|l| l.2).fold(0., f32::max);
    let role = |(i, (role, _, height, words))| match role {
        "center" if !titled && Some(i) == largest => ("title", words),
        // Lines at the foot of the page belong to no title.
        "center" if height * 4. < top => ("", words),
        "center" => ("subtitle", words),
        role => (role, words),
    };
    lines.into_iter().enumerate().map(role).collect()
}

// Name each capo and every tuning but the guitar's usual one, from the lowest string.
fn tuning(root: Node) -> String {
    let mut lines: Vec<String> = vec![];
    let mut add = |line| {
        if !lines.contains(&line) {
            lines.push(line);
        }
    };
    let details = |d: &Node| d.has_tag_name("staff-details");
    for d in root.descendants().filter(details) {
        let mut strings: Vec<_> = children(d, "staff-tuning")
            .map(|t| {
                let alter = alteration(text(t, "tuning-alter")).unwrap_or(0);
                let name = text(t, "tuning-step").to_owned() + views::accidental_text(alter);
                let line = attr::<u8>(t, "line").unwrap_or(0);
                (line, name, text(t, "tuning-octave"))
            })
            .collect();
        strings.sort_by_key(|s| s.0);
        let pitches: String = strings.iter().map(|s| s.1.clone() + s.2).collect();
        let names: Vec<_> = strings.into_iter().map(|s| s.1).collect();
        if !names.is_empty() && pitches != "E2A2D3G3B3E4" {
            add(format!("Tuning: {}", names.join(" ")));
        }
        if let Some(fret) = parsed::<u8>(d, "capo").filter(|&f| f > 0) {
            add(format!("Capo {fret}"));
        }
    }
    lines.join("\n")
}

// Brackets hug the staves. Other symbols stand outside them, smallest first.
fn part_groups(root: Node, parts: &BTreeMap<Option<&str>, RangeInclusive<usize>>) -> Vec<Group> {
    let mut groups = vec![];
    let mut open: Vec<(Node, Vec<&RangeInclusive<usize>>)> = vec![];
    for n in children(root, "part-list").flat_map(|l| l.children()) {
        if n.has_tag_name("score-part") {
            let staves = parts.get(&n.attribute("id"));
            for (_, inside) in &mut open {
                inside.extend(staves);
            }
        } else if n.attribute("type") == Some("start") {
            open.push((n, vec![]));
        } else if n.attribute("type") == Some("stop")
            && let Some(i) = open.iter().rposition(|o| number(o.0) == number(n))
        {
            let (start, inside) = open.remove(i);
            if inside.len() > 1 {
                let first = inside.iter().map(|r| *r.start()).min().unwrap();
                let last = inside.iter().map(|r| *r.end()).max().unwrap();
                groups.push(Group {
                    staves: first..=last,
                    symbol: text(start, "group-symbol").into(),
                    barline: text(start, "group-barline") == "yes",
                });
            }
        }
    }
    groups.sort_by_key(|g| (g.symbol != "bracket", g.staves.end() - g.staves.start()));
    groups
}

pub(super) fn step_index(s: &str) -> Result<usize, String> {
    "CDEFGAB"
        .find(s)
        .filter(|_| s.len() == 1)
        .ok_or_else(|| "bad pitch".into())
}

// Accidentals are stored in quarter steps, including in the measure state.
pub(super) fn alteration(s: &str) -> Result<i8, String> {
    if s.is_empty() {
        return Ok(0);
    }
    let a = s.parse::<f32>().map_err(|_| "unsupported alteration")? * 2.;
    if a.fract() != 0. || a.abs() > 4. {
        return Err("unsupported alteration".into());
    }
    Ok(a as i8)
}
pub(super) fn accidental(a: i8) -> u16 {
    [
        0xe264, 0xe281, 0xe260, 0xe280, 0xe261, 0xe282, 0xe262, 0xe283, 0xe263,
    ][(a + 4) as usize]
}

fn named_accidental(name: &str) -> Option<u16> {
    Some(match name {
        "flat-up" => 0xe270,
        "flat-down" => 0xe271,
        "natural-up" => 0xe272,
        "natural-down" => 0xe273,
        "sharp-up" => 0xe274,
        "sharp-down" => 0xe275,
        "quarter-flat" => 0xe280,
        "three-quarters-flat" => 0xe281,
        "quarter-sharp" => 0xe282,
        "three-quarters-sharp" => 0xe283,
        "koron" => 0xe460,
        "sori" => 0xe461,
        "slash-flat" => 0xe442,
        "double-slash-flat" => 0xe440,
        "slash-sharp" => 0xe447,
        "flat" | "natural-flat" => 0xe260,
        "natural" => 0xe261,
        "sharp" | "natural-sharp" => 0xe262,
        "double-sharp" | "sharp-sharp" => 0xe263,
        "flat-flat" => 0xe264,
        _ => return None,
    })
}

// A notehead that prints nothing.
pub(super) const NO_HEAD: u16 = 0;

// Quantize only column keys, never the accumulating MusicXML cursor.
fn ticks(q: f64) -> u32 {
    (q * TICKS_PER_QUARTER as f64).round() as u32
}
