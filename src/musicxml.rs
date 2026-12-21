use super::*;
use roxmltree::Node;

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

fn note_value(n: Node, duration: f64, chord_value: Option<u16>) -> Result<u16, String> {
    match text(n, "type") {
        "breve" | "whole" => Ok(0),
        "half" => Ok(1),
        "quarter" => Ok(2),
        "eighth" => Ok(3),
        "16th" => Ok(4),
        "32nd" => Ok(5),
        "64th" => Ok(6),
        "128th" => Ok(7),
        "256th" => Ok(8),
        "" if let Some(value) = chord_value => Ok(value),
        "" if duration >= 3. && has(n, "rest") => Ok(0),
        "" if duration > 0. => Ok((2. - duration.log2()).round().clamp(0., 8.) as u16),
        "" if has(n, "grace") => Ok(3),
        "" if has(n, "rest") => Ok(0),
        _ => Err("unsupported note value".into()),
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

impl Score {
    pub fn has_tab(&self) -> bool {
        self.bars
            .iter()
            .any(|b| b.staves.iter().any(|s| s.strings > 0))
    }
    /// Read uncompressed MusicXML. All parts must have the same written bar sequence.
    pub fn parse(xml: &str) -> Result<Self, String> {
        let opts = roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: 2_000_000,
            ..Default::default()
        };
        let doc = roxmltree::Document::parse_with_options(xml, opts).map_err(|e| e.to_string())?;
        let root = doc.root_element();
        if !root.has_tag_name("score-partwise") {
            return Err("expected score-partwise".into());
        }
        let mut score = Self {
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
            let count = text(part, "staves").parse::<usize>().unwrap_or(1);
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
            let drums: std::collections::BTreeMap<_, _> = name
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
                let (mut t, mut prev) = (0.0_f64, 0);
                b.staves.extend(&staves);
                let mut chord_start = b.notes.len();
                let mut figure_offset = 0.;
                let mut alterations = std::collections::BTreeMap::new();
                for n in m.children().filter(Node::is_element) {
                    let dt = text(n, "duration").parse::<u32>().unwrap_or(0) as f64 / divisions;
                    match n.tag_name().name() {
                        "attributes" => {
                            if let Ok(r) = text(n, "multiple-rest").parse() {
                                b.rests = r;
                            }
                            if let Ok(d) = text(n, "divisions").parse::<u32>() {
                                divisions = d.max(1) as f64;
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
                                        s.key = fifths;
                                        s.minor = minor;
                                        s.custom = custom;
                                    }
                                }
                            }
                            if let (Ok(a), Ok(d)) =
                                (text(n, "beats").parse(), text(n, "beat-type").parse())
                            {
                                let symbol = n
                                    .children()
                                    .find(|c| c.has_tag_name("time"))
                                    .and_then(|c| c.attribute("symbol"));
                                b.meter = Some(match (symbol, a, d) {
                                    (Some("common"), 4, 4) => Meter::Symbol(0xe08a),
                                    (Some("cut"), 2, 2) => Meter::Symbol(0xe08b),
                                    _ => Meter::Numbers(a, d),
                                });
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
                        "backup" => t -= dt,
                        "forward" => t += dt,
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
                                            b.marks.push(Mark {
                                                staff: 0,
                                                time: u32::MAX,
                                                kind: "words".into(),
                                                text: format!("×{times}"),
                                                nashville: None,
                                                below: false,
                                            });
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
                            let chord = has(n, "chord");
                            if !chord {
                                chord_start = b.notes.len();
                                prev = ticks(t);
                                t += dt;
                            }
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
                            let staff = b.staff_at(staff_index, prev);
                            if styles[j].0 != 0 {
                                continue;
                            }
                            if staff.strings > 0 || staves.iter().all(|s| s.strings == 0) {
                                tab::effects(n, b, staff_index, prev);
                            }
                            let voice = text(n, "voice").parse().unwrap_or(1);
                            // Group chord heads by staff and voice.
                            if chord && chord_start == b.notes.len() {
                                return Err("orphan chord".into());
                            }
                            let index = b.notes[chord_start..]
                                .iter()
                                .position(|a| a.staff == staff_index && a.voice == voice)
                                .map_or(b.notes.len(), |i| chord_start + i);
                            if index == b.notes.len() {
                                let chord_value = chord.then(|| b.notes[chord_start].value);
                                let value = note_value(n, dt, chord_value)?;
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
                                b.notes.push(Note {
                                    id: n.attribute("id").unwrap_or("").into(),
                                    staff: staff_index,
                                    voice,
                                    time: prev,
                                    value,
                                    heads: vec![],
                                    stem: match text(n, "stem") {
                                        "up" => Some(true),
                                        "down" => Some(false),
                                        _ => None,
                                    },
                                    beam: text(n, "beam").into(),
                                    dots: n.children().filter(|d| d.has_tag_name("dot")).count(),
                                    grace: has(n, "grace"),
                                    slur: span(n, &["slur"]),
                                    marks,
                                    lyrics: vec![],
                                    dx: 0.,
                                    breve: text(n, "type") == "breve",
                                    grace_slash: n.children().any(|c| {
                                        c.has_tag_name("grace")
                                            && c.attribute("slash") == Some("yes")
                                    }),
                                    tuplet: if span(n, &["tuplet"]).0 {
                                        text(n, "actual-notes").into()
                                    } else {
                                        String::new()
                                    },
                                });
                            }
                            let note = &mut b.notes[index];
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
                                    head(n, &staff, j, &mut alterations)?
                                };
                                h.y += octaves[j];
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
                    b.duration = b.duration.max(ticks(t));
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
    state: &mut std::collections::BTreeMap<(usize, i16), i8>,
) -> Result<Head, String> {
    let step = text(n, "step");
    let index = step_index(step)?;
    let octave = text(n, "octave")
        .parse::<u8>()
        .ok()
        .filter(|&v| v <= 9)
        .ok_or("bad octave")?;
    // Diatonic steps from C0, not sounding MIDI pitches.
    let pitch = 7 * i16::from(octave) + index as i16;
    let top = match staff.clef {
        0xe062 => 24,
        0xe064 => 17,
        0xe065 => 31,
        0xe05c => 28,
        0xe052 => 25,
        0xe053 => 39,
        _ => 32,
    } + 2 * (i16::from(staff.lines) - i16::from(staff.line));
    let tie = span(n, &[if has(n, "tied") { "tied" } else { "tie" }]);
    let alter = alteration(text(n, "alter"))?;
    let key = staff.alter(index);
    let old = state.insert((j, pitch), alter).unwrap_or(key);
    let accidental = match text(n, "accidental") {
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
        pitch: Some(Pitch {
            step: index,
            octave,
            alter,
        }),
        color: None,
        id: n.attribute("id").unwrap_or("").into(),
        y: f32::from(top - pitch) * 0.5,
        accidental,
        dx: 0.,
        accidental_x: 0.,
        fret: None,
        slide: false,
        symbol: None,
        tie,
    })
}

// Quantize only column keys, never the accumulating MusicXML cursor.
fn ticks(q: f64) -> u32 {
    (q * TICKS_PER_QUARTER as f64).round() as u32
}
