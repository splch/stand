use super::*;
use roxmltree::Node;
use std::{
    collections::{BTreeMap, BTreeSet},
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
fn hidden(node: Node) -> bool {
    node.attribute("print-object") == Some("no")
}
// Attributes without a staff number apply to the whole part.
fn applies(node: Node, staff: usize) -> bool {
    attr::<usize>(node, "number").is_none_or(|n| n == staff + 1)
}
pub(super) fn span(node: Node, tags: &[&str]) -> (bool, bool) {
    let at = |end| {
        node.descendants()
            .any(|n| tags.contains(&n.tag_name().name()) && n.attribute("type") == Some(end))
    };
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

fn note_value(n: Node, first: Node, duration: f64) -> Result<i8, String> {
    match inherited(n, first, "type") {
        "" if duration >= 3. && has(first, "rest") => Ok(0),
        "" if duration > 0. => Ok((2. - duration.log2()).round().clamp(-3., 10.) as i8),
        "" if has(first, "grace") => Ok(3),
        "" if has(first, "rest") => Ok(0),
        name => value(name).ok_or_else(|| format!("unsupported note value '{name}'")),
    }
}

// Numbered notation encodes octave dots in the lyric color.
fn octave_dots(lyric: Node) -> i8 {
    if lyric.attribute("name") != Some("note numbers") {
        return 0;
    }
    let color = lyric.attribute("color").unwrap_or("");
    match u16::from_str_radix(color.trim_start_matches("#00"), 16) {
        Ok(code @ 257..=260) => (code - 256) as i8,
        Ok(code @ 513..=516) => -((code - 512) as i8),
        _ => 0,
    }
}

fn number(n: Node) -> u8 {
    attr(n, "number").unwrap_or(1)
}

fn side(n: Node) -> Option<f32> {
    match n.attribute("placement").or(n.attribute("orientation")) {
        Some("above" | "over") => Some(-1.),
        Some("below" | "under") => Some(1.),
        _ => None,
    }
}

fn beams(n: Node) -> [Beam; 8] {
    let mut levels = [Beam::None; 8];
    for beam in children(n, "beam") {
        if let Some(level) = levels.get_mut(usize::from(number(beam)).wrapping_sub(1)) {
            *level = match beam.text().unwrap_or("").trim() {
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
fn rest_position(n: Node, staff: Staff) -> Option<f32> {
    let rest = children(n, "rest").next()?;
    let step = step_index(text(rest, "display-step")).ok()? as i16;
    let octave = parsed::<u8>(rest, "display-octave").filter(|&o| o <= 9)?;
    Some(f32::from(staff.top_pitch() - 7 * i16::from(octave) - step) / 2.)
}

struct Chord<'a, 'input> {
    first: Node<'a, 'input>,
    duration: f64,
    onset: u32,
    start: usize,
}

impl Note {
    fn read(
        n: Node,
        chord: &Chord,
        staff: usize,
        voice: u32,
        state: Staff,
    ) -> Result<Self, String> {
        let first = chord.first;
        let stem = inherited(n, first, "stem");
        let grace = children(first, "grace").next();
        let marks = [
            ("down-bow", 0xe610),
            ("up-bow", 0xe612),
            ("tenuto", 0xe4a4),
            ("strong-accent", 0xe4ac),
            ("trill-mark", 0xe566),
            ("turn", 0xe567),
            ("fermata", 0xe4c0),
            ("mordent", 0xe56d),
            ("inverted-mordent", 0xe56c),
            ("accent", 0xe4a0),
            ("staccato", 0xe4a2),
        ];
        let tuplet = span(n, &["tuplet"]).0;
        Ok(Self {
            id: n.attribute("id").unwrap_or("").into(),
            staff,
            voice,
            time: chord.onset,
            value: note_value(n, first, chord.duration)?,
            stem: match stem {
                "up" => Some(true),
                "down" => Some(false),
                _ => None,
            },
            stemless: stem == "none",
            beams: beams(if has(n, "beam") { n } else { first }),
            dots: children(first, "dot").count(),
            grace: grace.is_some(),
            grace_slash: grace.is_some_and(|c| c.attribute("slash") == Some("yes")),
            rest_y: rest_position(n, state),
            marks: marks
                .into_iter()
                .filter_map(|(tag, code)| has(n, tag).then_some(code))
                .collect(),
            tuplet: if tuplet { text(n, "actual-notes") } else { "" }.into(),
            ..Self::default()
        })
    }

    fn notations(&mut self, n: Node) {
        for e in n.descendants().filter(Node::is_element) {
            match e.tag_name().name() {
                "slur" | "glissando" if matches!(e.attribute("type"), Some("start" | "stop")) => {
                    self.spans.push(Span {
                        number: number(e),
                        start: e.attribute("type") == Some("start"),
                        side: side(e),
                        glissando: e.has_tag_name("glissando"),
                    })
                }
                "tremolo" => self.tremolo = parsed::<u8>(e, "tremolo").unwrap_or(0).min(8),
                "arpeggiate" => {
                    self.arpeggio = Some(match e.attribute("direction") {
                        Some("down") => 1,
                        Some("up") => -1,
                        _ => 0,
                    })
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

impl Bar {
    // A MusicXML backup can move the next voice behind a clef change.
    fn staff_at(&self, staff: usize, time: u32) -> Staff {
        self.clefs
            .iter()
            .rev()
            .find(|&&(s, t, _)| s == staff && t <= time)
            .map_or(self.staves[staff], |(_, _, s)| *s)
    }

    fn barline(&mut self, n: Node) {
        for e in n.children().filter(Node::is_element) {
            match e.tag_name().name() {
                "repeat" if e.attribute("direction") == Some("forward") => self.repeat = true,
                "repeat" => {
                    self.end = "repeat".into();
                    if let Some(times) = e.attribute("times").filter(|s| *s != "2") {
                        let label = format!("×{times}");
                        self.marks
                            .push(Mark::new(0, u32::MAX, "words", label, false));
                    }
                }
                "bar-style" if n.attribute("location") != Some("left") => {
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

type Log<'a> = Option<&'a mut Vec<String>>;

fn warn(log: &mut Vec<String>, n: Node, message: String) {
    if log.len() < 16 {
        log.push(format!("byte {}: {message}", n.range().start));
    }
}

// Cursor and staff state for one part. Accidentals and chords reset at each bar.
struct Part<'a, 'input> {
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
    alterations: BTreeMap<(usize, i16), i8>,
}

impl<'a, 'input> Part<'a, 'input> {
    fn new(
        part: Node<'a, 'input>,
        name: Option<Node<'a, 'input>>,
        offset: usize,
        count: usize,
    ) -> Self {
        let staff = Staff {
            clef: 0xe050,
            lines: 5,
            line: 2,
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
            alterations: BTreeMap::new(),
        }
    }

    fn measure(
        &mut self,
        m: Node<'a, 'input>,
        b: &mut Bar,
        frames: &mut Vec<(String, Vec<i16>)>,
        mut log: Log,
    ) -> Result<(), String> {
        self.time = 0.;
        self.figures = 0.;
        self.lead = None;
        self.alterations.clear();
        b.staves.extend(&self.staves);
        for n in m.children().filter(Node::is_element) {
            let dt = self.duration(n, log.as_deref_mut());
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
                    marks::read(n, b, self.offset + j, at, &mut self.octaves[j], frames);
                }
                "note" => self.note(n, b, dt, log.as_deref_mut())?,
                _ => (),
            }
        }
        b.styles.extend(&self.styles);
        Ok(())
    }

    fn advance(&mut self, b: &mut Bar, dt: f64) {
        self.time += dt;
        b.duration = b.duration.max(ticks(self.time));
    }

    // Recovery takes a missing duration from the written note value.
    fn duration(&self, n: Node, log: Log) -> f64 {
        let written = text(n, "duration");
        if let Some(log) = log
            && n.has_tag_name("note")
            && written.parse::<f64>().is_err()
            && !has(n, "grace")
            && !has(n, "chord")
            && let Some(v) = value(text(n, "type"))
        {
            warn(log, n, "inferred the duration from the note value".into());
            let dots = children(n, "dot").count() as i32;
            let ratio = |tag| positive(text(n, tag)).unwrap_or(1.);
            return 2_f64.powi(2 - i32::from(v))
                * (2. - 0.5_f64.powi(dots))
                * ratio("normal-notes")
                / ratio("actual-notes");
        }
        positive(written).unwrap_or(0.) / self.divisions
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
            let s = self.staves.get_mut(j).ok_or("invalid clef staff")?;
            s.hide_clef = hidden(c);
            s.line = parsed(c, "line").unwrap_or(2).clamp(1, 5);
            s.clef = match (text(c, "sign"), text(c, "clef-octave-change")) {
                ("G", "-1") => 0xe052,
                ("G", "1") => 0xe053,
                ("G", _) => 0xe050,
                ("F", "-1") => 0xe064,
                ("F", "1") => 0xe065,
                ("F", _) => 0xe062,
                ("C", _) => 0xe05c,
                ("percussion", _) => 0xe069,
                ("TAB", _) => {
                    s.strings = 6.max(self.strings);
                    s.paired = j > 0;
                    s.key = 0;
                    0xe06d
                }
                _ => return Err("unsupported clef".into()),
            };
            if now > 0 {
                b.clefs.push((self.offset + j, now, *s));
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
                    Some(lines) => s.lines = lines.clamp(1, 5),
                    None => (),
                }
                for style in d.children() {
                    let on = style.attribute("type") == Some("start");
                    match style.tag_name().name() {
                        "measure-repeat" if on => {
                            self.styles[i].0 = parsed(d, "measure-repeat").unwrap_or(1)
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
            b.staves[self.offset..].copy_from_slice(&self.staves);
        }
        Ok(())
    }

    fn note(&mut self, n: Node<'a, 'input>, b: &mut Bar, dt: f64, log: Log) -> Result<(), String> {
        self.figures = 0.;
        // Hidden heads still set the onset and advance the cursor.
        if !has(n, "chord") {
            self.lead = Some(Chord {
                first: n,
                duration: dt,
                onset: ticks(self.time),
                start: b.notes.len(),
            });
            self.advance(b, dt);
        }
        let chord = self.lead.as_ref().ok_or("orphan chord")?;
        if hidden(n) {
            return Ok(());
        }
        let j = parsed::<usize>(n, "staff").unwrap_or(1).wrapping_sub(1);
        if j >= self.staves.len() {
            return Err("invalid note staff".into());
        }
        let (repeat, slash) = self.styles[j];
        if repeat != 0 {
            return Ok(());
        }
        let index = self.offset + j;
        let staff = b.staff_at(index, chord.onset);
        if staff.strings > 0 || self.staves.iter().all(|s| s.strings == 0) {
            tab::effects(n, b, index, chord.onset);
        }
        let id = match inherited(n, chord.first, "voice") {
            "" => "1",
            id => id,
        };
        let next = self.voices.len() as u32;
        let voice = *self.voices.entry(id).or_insert(next);
        let same = |a: &Note| a.staff == index && a.voice == voice;
        let at = match b.notes[chord.start..].iter().position(same) {
            Some(i) => chord.start + i,
            None => {
                b.notes.push(Note::read(n, chord, index, voice, staff)?);
                b.notes.len() - 1
            }
        };
        let note = &mut b.notes[at];
        note.notations(n);
        for l in children(n, "lyric") {
            let verse = attr::<usize>(l, "number").unwrap_or(note.lyrics.len() + 1);
            let mut s = text(l, "text").to_owned();
            if matches!(text(l, "syllabic"), "begin" | "middle") {
                s.push('-');
            }
            note.lyrics
                .push((verse.clamp(1, 64) - 1, s, octave_dots(l)));
        }
        if has(n, "rest") {
            return Ok(());
        }
        let mut h = if staff.strings > 0 {
            tab::fret(n, staff)?
        } else if has(n, "unpitched") {
            let instrument = children(n, "instrument").next();
            let key = instrument.and_then(|c| self.drums.get(c.attribute("id")?));
            let mut h = tab::unpitched(n, key.copied());
            if staff.lines < 5 {
                h.y = (h.y - 2. + staff.height() / 2.).clamp(0., staff.height());
            }
            h
        } else {
            let mut h = head(n, &staff, j, &mut self.alterations, log)?;
            h.y += self.octaves[j];
            h
        };
        h.id = n.attribute("id").unwrap_or("").into();
        h.symbol = match text(n, "notehead") {
            "x" => Some(0xe0a9),
            "circle-x" => Some(0xe0b3),
            "diamond" => Some(0xe0db),
            "triangle" => Some(0xe0be),
            "slash" => Some(0xe100),
            "square" => Some(0xe1b2 + u16::from(note.value >= 2)),
            name => views::shape(name, note.value).or(h.symbol),
        };
        if slash {
            h.y = 2.;
            h.symbol = Some(0xe100);
            h.accidental = None;
        }
        note.heads.push(h);
        Ok(())
    }
}

impl Score {
    pub fn has_tab(&self) -> bool {
        self.bars
            .iter()
            .any(|b| b.staves.iter().any(|s| s.strings > 0))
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
        let (doc, warnings) = reader.parse(xml, recover)?;
        let root = doc.root_element();
        if !root.has_tag_name("score-partwise") {
            return Err("expected score-partwise".into());
        }
        let title = match text(root, "work-title") {
            "" => text(root, "movement-title"),
            s => s,
        };
        let composer = root
            .descendants()
            .find(|n| n.has_tag_name("creator") && n.attribute("type") == Some("composer"));
        let mut score = Self {
            warnings,
            title: title.into(),
            composer: composer.and_then(|n| n.text()).unwrap_or("").into(),
            frames: vec![],
            figure_height: 0.,
            tuning: String::new(),
            names: vec![],
            short: vec![],
            bars: vec![],
        };
        for (p, part) in children(root, "part").enumerate() {
            let offset = score.names.len();
            let count = if recover && !has(part, "staves") && two_staves(part) {
                score.warnings.push(format!(
                    "part {}: inferred two staves from clefs and notes",
                    p + 1
                ));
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
                labels[offset] = name.map_or("", |n| text(n, tag)).into();
            }
            let paired = offset > 0 && id.is_some_and(|id| id.ends_with("-tab"));
            let mut state = Part::new(part, name, offset, count);
            let mut measures = 0;
            for (i, m) in children(part, "measure").enumerate() {
                if p == 0 {
                    score.bars.push(Bar::default());
                }
                let b = score.bars.get_mut(i).ok_or("unequal parts")?;
                b.ids.push(match m.attribute("id") {
                    Some(id) => id.into(),
                    None => format!("p{p}m{i}"),
                });
                let log = recover.then_some(&mut score.warnings);
                state.measure(m, b, &mut score.frames, log)?;
                b.staves[offset].paired |= paired;
                measures += 1;
            }
            if measures != score.bars.len() {
                return Err("unequal parts".into());
            }
        }
        if score.bars.is_empty() {
            return Err("no measures".into());
        }
        // Text lengths become skyline widths. Refuse pathological inputs before layout.
        if root
            .descendants()
            .any(|n| n.is_text() && n.text().is_some_and(|s| s.len() > 8192))
        {
            return Err("oversized text run".into());
        }
        spacing::prepare(&mut score.bars)?;
        Ok(score)
    }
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

fn head(
    n: Node,
    staff: &Staff,
    j: usize,
    state: &mut BTreeMap<(usize, i16), i8>,
    log: Log,
) -> Result<Head, String> {
    let step = step_index(text(n, "step"))?;
    let written = text(n, "octave");
    let octave = match (written.parse::<i8>(), log) {
        (Ok(o @ 0..=9), _) => o,
        (Ok(o @ (-1 | 10)), Some(log)) => {
            warn(log, n, format!("kept out-of-range octave {o}"));
            o
        }
        _ => return Err(format!("bad octave '{written}'")),
    };
    let alter = alteration(text(n, "alter"))?;
    let pitch = Pitch {
        step,
        octave,
        alter,
    };
    let position = pitch.position();
    let tag = if has(n, "tied") { "tied" } else { "tie" };
    let tie = span(n, &[tag]);
    let end = if tie.0 { "start" } else { "stop" };
    let tied = n
        .descendants()
        .find(|e| e.has_tag_name(tag) && e.attribute("type") == Some(end));
    let old = state
        .insert((j, position), alter)
        .unwrap_or(staff.alter(step));
    let accidental = match text(n, "accidental") {
        "flat-up" => Some(0xe270),
        "flat-down" => Some(0xe271),
        "quarter-flat" => Some(0xe280),
        "three-quarters-flat" => Some(0xe281),
        "quarter-sharp" => Some(0xe282),
        "three-quarters-sharp" => Some(0xe283),
        "koron" => Some(0xe460),
        "sori" => Some(0xe461),
        "slash-flat" => Some(0xe442),
        "double-slash-flat" => Some(0xe440),
        "slash-sharp" => Some(0xe447),
        "flat" | "natural-flat" => Some(0xe260),
        "natural" => Some(0xe261),
        "sharp" | "natural-sharp" => Some(0xe262),
        "double-sharp" => Some(0xe263),
        "flat-flat" => Some(0xe264),
        "" => (old != alter && !tie.1).then(|| accidental(alter)),
        _ => return Err("unsupported accidental".into()),
    };
    Ok(Head {
        pitch: Some(pitch),
        y: f32::from(staff.top_pitch() - position) * 0.5,
        accidental,
        tie,
        tie_number: tied.map_or(1, number),
        tie_side: tied.and_then(side),
        ..Head::default()
    })
}

// Quantize only column keys, never the accumulating MusicXML cursor.
fn ticks(q: f64) -> u32 {
    (q * TICKS_PER_QUARTER as f64).round() as u32
}
