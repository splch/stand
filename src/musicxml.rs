use super::*;
use roxmltree::Node;
use std::collections::BTreeMap;

pub(super) fn text<'a>(node: Node<'a, '_>, tag: &str) -> &'a str {
    node.descendants()
        .find(|n| n.has_tag_name(tag))
        .and_then(|n| n.text())
        .unwrap_or("")
        .trim()
}
fn has(node: Node, tag: &str) -> bool {
    node.descendants().any(|n| n.has_tag_name(tag))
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
        "" if n != first => text(first, tag),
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
    let color = lyric
        .attribute("color")
        .unwrap_or("")
        .trim_start_matches("#00");
    match u16::from_str_radix(color, 16) {
        Ok(code @ 257..=260) => (code - 256) as i8,
        Ok(code @ 513..=516) => -((code - 512) as i8),
        _ => 0,
    }
}

fn number(n: Node) -> u8 {
    n.attribute("number")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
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
    for beam in n.children().filter(|e| e.has_tag_name("beam")) {
        let i = number(beam) as usize;
        if !(1..=8).contains(&i) {
            continue;
        }
        levels[i - 1] = match beam.text().unwrap_or("").trim() {
            "begin" => Beam::Begin,
            "continue" => Beam::Continue,
            "end" => Beam::End,
            "forward hook" => Beam::Forward,
            "backward hook" => Beam::Backward,
            _ => Beam::None,
        };
    }
    levels
}

// Ignore invalid rest positions. Invalid pitches still fail to parse.
fn rest_position(n: Node, staff: Staff) -> Option<f32> {
    let rest = n.children().find(|c| c.has_tag_name("rest"))?;
    let step = step_index(text(rest, "display-step")).ok()? as i16;
    let octave = text(rest, "display-octave")
        .parse::<u8>()
        .ok()
        .filter(|&o| o <= 9)?;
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
        let grace = first.children().find(|c| c.has_tag_name("grace"));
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
        ]
        .into_iter()
        .filter_map(|(tag, code)| has(n, tag).then_some(code))
        .collect();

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
            beams: beams(if n != first && has(n, "beam") {
                n
            } else {
                first
            }),
            dots: first.children().filter(|d| d.has_tag_name("dot")).count(),
            grace: grace.is_some(),
            grace_slash: grace.is_some_and(|c| c.attribute("slash") == Some("yes")),
            rest_y: rest_position(n, state),
            marks,
            tuplet: if span(n, &["tuplet"]).0 {
                text(n, "actual-notes").into()
            } else {
                String::new()
            },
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
                "tremolo" => {
                    self.tremolo = e.text().unwrap_or("").parse::<u8>().unwrap_or(0).min(8)
                }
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
        let mut groups = vec![];
        for beats in time.children().filter(|e| e.has_tag_name("beats")) {
            let unit = beats.next_sibling_element()?.text()?.trim();
            let beats = beats.text()?.replace(' ', "");
            let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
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
}

// Infer a missing count only when both opening clefs and notes agree.
fn two_staves(part: Node) -> bool {
    let Some(first) = part.children().find(|n| n.has_tag_name("measure")) else {
        return false;
    };
    let clefs = first
        .descendants()
        .filter(|n| n.has_tag_name("clef"))
        .map(|n| n.attribute("number"));
    if !clefs.eq([Some("1"), Some("2")]) {
        return false;
    }
    let mut seen = [false; 2];
    for note in part.descendants().filter(|n| n.has_tag_name("note")) {
        match text(note, "staff") {
            "1" => seen[0] = true,
            "2" => seen[1] = true,
            "" => (),
            _ => return false,
        }
    }
    seen == [true, true]
}

fn positive_divisions(s: &str) -> Option<f64> {
    let s = s.strip_prefix('+').unwrap_or(s);
    if !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    s.parse().ok().filter(|&n| n > 0. && n <= u32::MAX as f64)
}

impl Score {
    pub fn has_tab(&self) -> bool {
        self.bars
            .iter()
            .any(|b| b.staves.iter().any(|s| s.strings > 0))
    }

    /// Read partwise MusicXML and record repairs in [Score::warnings].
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
        let mut score = Self {
            warnings,
            title: text(root, "work-title").into(),
            composer: root
                .descendants()
                .find(|n| n.has_tag_name("creator") && n.attribute("type") == Some("composer"))
                .and_then(|n| n.text())
                .unwrap_or("")
                .into(),
            frames: vec![],
            figure_height: 0.,
            tuning: String::new(),
            names: vec![],
            short: vec![],
            bars: vec![],
        };
        if score.title.is_empty() {
            score.title = text(root, "movement-title").into();
        }
        for (p, part) in root
            .children()
            .filter(|n| n.has_tag_name("part"))
            .enumerate()
        {
            let offset = score.names.len();
            let declared = part.descendants().find(|n| n.has_tag_name("staves"));
            let count = if recover && declared.is_none() && two_staves(part) {
                score.warnings.push(format!(
                    "part {}: inferred two staves from clefs and notes",
                    p + 1
                ));
                2
            } else {
                declared
                    .and_then(|n| n.text()?.trim().parse().ok())
                    .unwrap_or(1)
            };
            if count == 0 || count > 64 - offset {
                return Err("invalid staff count".into());
            }
            let name = root.descendants().find(|n| {
                n.has_tag_name("score-part") && n.attribute("id") == part.attribute("id")
            });
            score.names.resize(offset + count, String::new());
            score.names[offset] = name.map(|n| text(n, "part-name")).unwrap_or("").into();
            score.short.resize(offset + count, String::new());
            score.short[offset] = name
                .map(|n| text(n, "part-abbreviation"))
                .unwrap_or("")
                .into();
            let mut staves = vec![
                Staff {
                    clef: 0xe050,
                    hide_clef: false,
                    hide_key: false,
                    lines: 5,
                    minor: false,
                    custom: [None; 7],
                    mode: NotationMode::Standard,
                    line: 2,
                    grand: false,
                    strings: 0,
                    paired: false,
                    key: 0
                };
                count
            ];
            staves[0].grand = count == 2;
            // Some seven-string exports still declare six lines. Honor every written position.
            let strings = part
                .descendants()
                .filter(|n| n.has_tag_name("string"))
                .filter_map(|n| n.text()?.trim().parse::<u8>().ok())
                .max()
                .unwrap_or(0)
                .min(12);
            let drums: BTreeMap<_, _> = name
                .into_iter()
                .flat_map(|n| n.descendants())
                .filter(|n| n.has_tag_name("midi-instrument"))
                .filter_map(|d| {
                    Some((
                        d.attribute("id")?,
                        text(d, "midi-unpitched")
                            .parse::<u8>()
                            .ok()?
                            .checked_sub(1)?,
                    ))
                })
                .collect();
            let mut styles = vec![(0, false); count];
            let mut octaves = vec![0.; count];
            let mut voices = BTreeMap::new();
            let mut divisions = 1.0;
            let mut measures = 0;
            for (i, m) in part
                .children()
                .filter(|n| n.has_tag_name("measure"))
                .enumerate()
            {
                if p == 0 {
                    score.bars.push(Bar::default());
                }
                let b = score.bars.get_mut(i).ok_or("unequal parts")?;
                b.ids.push(
                    m.attribute("id")
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("p{p}m{i}")),
                );
                measures += 1;
                let mut t = 0.0_f64;
                b.staves.extend(&staves);
                let mut lead = None;
                let mut figure_offset = 0.;
                let mut alterations = BTreeMap::new();
                for n in m.children().filter(Node::is_element) {
                    let dt = positive_divisions(text(n, "duration")).unwrap_or(0.) / divisions;
                    if !dt.is_finite() {
                        return Err("duration out of range".into());
                    }
                    match n.tag_name().name() {
                        "attributes" => {
                            if let Ok(r) = text(n, "multiple-rest").parse() {
                                b.rests = r;
                            }
                            if let Some(d) = positive_divisions(text(n, "divisions")) {
                                divisions = d;
                            }
                            for key in n.children().filter(|c| c.has_tag_name("key")) {
                                let mut custom = [None; 7];
                                for step in key.children().filter(|c| c.has_tag_name("key-step")) {
                                    let i = step_index(step.text().unwrap_or("").trim())?;
                                    let a = step
                                        .next_sibling_element()
                                        .filter(|e| e.has_tag_name("key-alter"))
                                        .and_then(|e| e.text())
                                        .ok_or("missing key alteration")?;
                                    custom[i] = Some(alteration(a.trim())?);
                                }
                                let target = key
                                    .attribute("number")
                                    .and_then(|v| v.parse::<usize>().ok());
                                let fifths =
                                    text(key, "fifths").parse::<i8>().unwrap_or(0).clamp(-7, 7);
                                let minor = text(key, "mode") == "minor";
                                for (i, s) in staves.iter_mut().enumerate() {
                                    if target.is_none_or(|j| j == i + 1) {
                                        s.hide_key = key.attribute("print-object") == Some("no");
                                        s.key = fifths;
                                        s.minor = minor;
                                        s.custom = custom;
                                    }
                                }
                            }
                            for time in n.children().filter(|c| {
                                c.has_tag_name("time") && c.attribute("print-object") != Some("no")
                            }) {
                                let Some(meter) = Meter::read(time) else {
                                    continue;
                                };
                                let target = time
                                    .attribute("number")
                                    .and_then(|v| v.parse::<usize>().ok());
                                for j in 0..count {
                                    if target.is_none_or(|k| k == j + 1) {
                                        b.meters.push((offset + j, meter.clone()));
                                    }
                                }
                            }
                            for c in n.children().filter(|c| c.has_tag_name("clef")) {
                                let j = c
                                    .attribute("number")
                                    .unwrap_or("1")
                                    .parse::<usize>()
                                    .unwrap_or(1);
                                let s = staves
                                    .get_mut(j.wrapping_sub(1))
                                    .ok_or("invalid clef staff")?;
                                s.hide_clef = c.attribute("print-object") == Some("no");
                                s.line = text(c, "line").parse().unwrap_or(2).clamp(1, 5);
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
                                        s.strings = 6.max(strings);
                                        s.paired = count > 1 && j > 1;
                                        s.key = 0;
                                        0xe06d
                                    }
                                    _ => return Err("unsupported clef".into()),
                                };
                                if ticks(t) > 0 {
                                    b.clefs.push((offset + j - 1, ticks(t), *s));
                                }
                            }
                            for d in n.children().filter(|d| {
                                d.has_tag_name("staff-details") || d.has_tag_name("measure-style")
                            }) {
                                let target =
                                    d.attribute("number").and_then(|v| v.parse::<usize>().ok());
                                for (i, s) in staves
                                    .iter_mut()
                                    .enumerate()
                                    .filter(|(i, _)| target.is_none_or(|v| v == i + 1))
                                {
                                    if let Ok(lines) = text(d, "staff-lines").parse::<u8>() {
                                        if s.strings > 0 {
                                            s.strings = lines.clamp(2, 12).max(strings);
                                            s.clef = if lines <= 4 { 0xe06e } else { 0xe06d };
                                        } else {
                                            s.lines = lines.clamp(1, 5);
                                        }
                                    }
                                    for style in d.children().filter(Node::is_element) {
                                        let on = style.attribute("type") == Some("start");
                                        match style.tag_name().name() {
                                            "measure-repeat" => {
                                                styles[i].0 = if on {
                                                    text(d, "measure-repeat").parse().unwrap_or(1)
                                                } else {
                                                    0
                                                }
                                            }
                                            "slash" => styles[i].1 = on,
                                            _ => (),
                                        }
                                    }
                                }
                            }
                            if staves.iter().any(|s| s.strings > 0) {
                                staves[0].grand = false;
                            }
                            if ticks(t) == 0 {
                                b.staves[offset..].copy_from_slice(&staves);
                            }
                        }
                        "backup" => {
                            lead = None;
                            t = (t - dt).max(0.);
                        }
                        "forward" => {
                            lead = None;
                            t += dt;
                            b.duration = b.duration.max(ticks(t));
                        }
                        "barline" if p == 0 => {
                            for e in n.children().filter(Node::is_element) {
                                match e.tag_name().name() {
                                    "repeat" if e.attribute("direction") == Some("forward") => {
                                        b.repeat = true
                                    }
                                    "repeat" => {
                                        b.end = "repeat".into();
                                        if let Some(times) =
                                            e.attribute("times").filter(|s| *s != "2")
                                        {
                                            b.marks.push(Mark::new(
                                                0,
                                                u32::MAX,
                                                "words",
                                                format!("×{times}"),
                                                false,
                                            ));
                                        }
                                    }
                                    "bar-style" if n.attribute("location") != Some("left") => {
                                        b.end = text(n, "bar-style").into()
                                    }
                                    "ending" if e.attribute("type") == Some("start") => {
                                        b.ending = e.attribute("number").unwrap_or("").into()
                                    }
                                    "ending" => b.stop_ending = true,
                                    _ => (),
                                }
                            }
                        }
                        "direction" | "harmony" | "figured-bass"
                            if n.attribute("print-object") != Some("no") =>
                        {
                            let j = text(n, "staff")
                                .parse::<usize>()
                                .unwrap_or(1)
                                .clamp(1, count)
                                - 1;
                            let at = if n.has_tag_name("figured-bass") {
                                let start = ticks(t + figure_offset);
                                figure_offset += dt;
                                start
                            } else {
                                ticks(
                                    t + text(n, "offset").parse::<f64>().unwrap_or(0.) / divisions,
                                )
                            };
                            marks::read(n, b, offset + j, at, &mut octaves[j], &mut score.frames);
                        }
                        "note" => {
                            figure_offset = 0.;
                            // Hidden heads still set the onset and advance the cursor.
                            if !has(n, "chord") {
                                lead = Some(Chord {
                                    first: n,
                                    duration: dt,
                                    onset: ticks(t),
                                    start: b.notes.len(),
                                });
                                t += dt;
                                b.duration = b.duration.max(ticks(t));
                            }
                            let chord = lead.as_ref().ok_or("orphan chord")?;
                            if n.attribute("print-object") == Some("no") {
                                continue;
                            }
                            let j = text(n, "staff")
                                .parse::<usize>()
                                .unwrap_or(1)
                                .wrapping_sub(1);
                            if j >= count {
                                return Err("invalid note staff".into());
                            }
                            let staff_index = offset + j;
                            let staff = b.staff_at(staff_index, chord.onset);
                            if styles[j].0 != 0 {
                                continue;
                            }
                            if staff.strings > 0 || staves.iter().all(|s| s.strings == 0) {
                                tab::effects(n, b, staff_index, chord.onset);
                            }
                            let id = match inherited(n, chord.first, "voice") {
                                "" => "1",
                                id => id,
                            };
                            let next = voices.len() as u32;
                            let voice = *voices.entry(id).or_insert(next);
                            let note = match b.notes[chord.start..]
                                .iter_mut()
                                .find(|a| a.staff == staff_index && a.voice == voice)
                            {
                                Some(note) => note,
                                None => b.notes.push_mut(Note::read(
                                    n,
                                    chord,
                                    staff_index,
                                    voice,
                                    staff,
                                )?),
                            };
                            note.notations(n);
                            for l in n.children().filter(|l| l.has_tag_name("lyric")) {
                                let verse = l
                                    .attribute("number")
                                    .and_then(|s| s.parse::<usize>().ok())
                                    .unwrap_or(note.lyrics.len() + 1)
                                    .clamp(1, 64);
                                let mut s = text(l, "text").to_owned();
                                if matches!(text(l, "syllabic"), "begin" | "middle") {
                                    s.push('-');
                                }
                                note.lyrics.push((verse - 1, s, octave_dots(l)));
                            }
                            if !has(n, "rest") {
                                let mut h = if staff.strings > 0 {
                                    tab::fret(n, staff)?
                                } else if has(n, "unpitched") {
                                    let key = n
                                        .children()
                                        .find(|c| c.has_tag_name("instrument"))
                                        .and_then(|c| drums.get(c.attribute("id")?))
                                        .copied();
                                    let mut h = tab::unpitched(n, key);
                                    if staff.lines < 5 {
                                        h.y = (h.y - 2. + staff.height() / 2.)
                                            .clamp(0., staff.height());
                                    }
                                    h
                                } else {
                                    let warnings = recover.then_some(&mut score.warnings);
                                    head(n, &staff, j, &mut alterations, warnings)?
                                };
                                if h.pitch.is_some() {
                                    h.y += octaves[j];
                                }
                                h.symbol = match text(n, "notehead") {
                                    "x" => Some(0xe0a9),
                                    "circle-x" => Some(0xe0b3),
                                    "diamond" => Some(0xe0db),
                                    "triangle" => Some(0xe0be),
                                    "slash" => Some(0xe100),
                                    "square" => Some(0xe1b2 + u16::from(note.value >= 2)),
                                    name => views::shape(name, note.value).or(h.symbol),
                                };
                                if styles[j].1 {
                                    h.y = 2.;
                                    h.symbol = Some(0xe100);
                                    h.accidental = None;
                                }
                                note.heads.push(h);
                            }
                        }
                        _ => (),
                    }
                }
                b.styles.extend(&styles);
                if part.attribute("id").is_some_and(|id| id.ends_with("-tab")) && offset > 0 {
                    b.staves[offset].paired = true;
                }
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
    warnings: Option<&mut Vec<String>>,
) -> Result<Head, String> {
    let step = text(n, "step");
    let index = step_index(step)?;
    let written = text(n, "octave");
    let octave = match (written.parse::<i8>(), warnings) {
        (Ok(o @ 0..=9), _) => o,
        (Ok(o @ (-1 | 10)), Some(log)) => {
            if log.len() < 16 {
                let at = n.range().start;
                log.push(format!("byte {at}: kept out-of-range octave {o}"));
            }
            o
        }
        _ => return Err(format!("bad octave '{written}'")),
    };
    let pitch = Pitch {
        step: index,
        octave,
        alter: alteration(text(n, "alter"))?,
    };
    let position = pitch.position();
    let tag = if has(n, "tied") { "tied" } else { "tie" };
    let tie = span(n, &[tag]);
    let tied = n.descendants().find(|e| {
        e.has_tag_name(tag) && e.attribute("type") == Some(if tie.0 { "start" } else { "stop" })
    });
    let alter = pitch.alter;
    let key = staff.alter(index);
    let old = state.insert((j, position), alter).unwrap_or(key);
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
        "" if old == alter || tie.1 => None,
        "" => Some(accidental(alter)),
        _ => return Err("unsupported accidental".into()),
    };
    Ok(Head {
        pitch: Some(pitch),
        color: None,
        id: n.attribute("id").unwrap_or("").into(),
        y: f32::from(staff.top_pitch() - position) * 0.5,
        accidental,
        dx: 0.,
        accidental_x: 0.,
        fret: None,
        slide: false,
        symbol: None,
        tie,
        tie_number: tied.map_or(1, number),
        tie_side: tied.and_then(side),
    })
}

// Quantize only column keys, never the accumulating MusicXML cursor.
fn ticks(q: f64) -> u32 {
    (q * TICKS_PER_QUARTER as f64).round() as u32
}
