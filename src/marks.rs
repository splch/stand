use super::{musicxml::text, spacing::text_width, *};
use roxmltree::Node;
use std::collections::BTreeMap;

// Strip escaped font tags and expand signs with no Alto glyph.
fn plain(s: &str) -> String {
    let mut words = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '<'
            && let Some((tag, tail)) = chars.as_str().split_once('>')
            && matches!(tag.split_whitespace().next(), Some("font" | "/font"))
        {
            chars = tail.chars();
            continue;
        }
        words.push_str(match c as u32 {
            0xe040 => "|:",
            0xe041 => ":|",
            0xe094 => "(",
            0xe095 => ")",
            0xe201 => "┌",
            0xe203 => "┐",
            0xe51c => "8vb",
            0xe52b => "pp",
            0xe52c => "mp",
            0xe52d => "mf",
            0xe650 => "Ped.",
            0xe655 => "*",
            0xe66e => "R.H.",
            0xe6ae => "Crotales",
            0xe6d0 => "Timpani",
            0xe6d1 => "Snare drum",
            0xe6d2 => "Snare drum (snares off)",
            0xe6db => "Tambourine",
            0xe6f2 => "Claves",
            0xe6f8 => "Castanets",
            0xe700 => "Triangle",
            0xe720 => "Crash cymbals",
            0xe871 => "ø",
            0xea5c => "6+",
            0xea6c => "+",
            0xeb60 => "↑",
            0xeb61 | 0xeb71 => "↗",
            0xeb62 => "→",
            0xeb64 => "↓",
            0xeb73 => "↘",
            _ => {
                words.push(c);
                continue;
            }
        });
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

fn tempo(e: Node) -> String {
    let mut s = String::new();
    for c in e.children().filter(Node::is_element) {
        match c.tag_name().name() {
            "beat-unit" => {
                if !s.is_empty() {
                    s.push_str(" = ");
                }
                let unit = c.text().unwrap_or("").trim();
                if let Some(v) = musicxml::value(unit) {
                    s.push(char::from_u32(beat(v).into()).unwrap());
                } else {
                    s.push_str(unit);
                }
            }
            "beat-unit-dot" => s.push('𝅭'),
            "per-minute" => {
                s.push_str(" = ");
                s.push_str(c.text().unwrap_or(""));
            }
            _ => (),
        }
    }
    s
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

enum Run<'a> {
    Words(&'a str),
    Sign(u16, f32),
}

// Use the same advances for measuring and drawing mixed text.
fn runs(s: &str, size: f32, mut draw: impl FnMut(f32, Run)) -> f32 {
    let mut x = 0.;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        let Some(code) = symbol(c) else { continue };
        let words = &s[start..i];
        let width = text_width(words, size);
        draw(x + width / 2., Run::Words(words));
        x += width;
        let scale = size * 0.39;
        draw(x, Run::Sign(code, scale));
        x += (font::glyph(code).0 + 0.25) * scale;
        start = i + c.len_utf8();
    }
    let width = text_width(&s[start..], size);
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
        }
    }
    pub fn width(&self, size: f32) -> f32 {
        self.text
            .lines()
            .map(|s| text_width(s, size))
            .fold(0., f32::max)
    }
}

fn harmony(n: Node, numbers: Option<Staff>) -> String {
    if text(n, "kind") == "none" {
        return "N.C.".into();
    }
    let k = n.children().find(|k| k.has_tag_name("kind")).unwrap_or(n);
    let symbols = k.attribute("use-symbols") == Some("yes");
    let kind = match text(n, "kind") {
        "major" => ["", ""],
        "minor" => ["m", "-"],
        "augmented" => ["aug", "+"],
        "diminished" => ["dim", "°"],
        "major-seventh" => ["Maj7", "△7"],
        "minor-seventh" => ["m7", "-7"],
        "diminished-seventh" => ["dim7", "°7"],
        "augmented-seventh" => ["aug7", "+7"],
        "half-diminished" => ["m7♭5", "ø"],
        "major-minor" => ["mMaj7", "-△7"],
        "minor-sixth" => ["m6", "-6"],
        "minor-ninth" => ["m9", "-9"],
        "major-ninth" => ["Maj9", "△9"],
        "major-11th" => ["Maj11", "△11"],
        "minor-11th" => ["m11", "-11"],
        "major-13th" => ["Maj13", "△13"],
        "minor-13th" => ["m13", "-13"],
        "dominant" => ["7"; 2],
        "dominant-ninth" => ["9"; 2],
        "dominant-11th" => ["11"; 2],
        "dominant-13th" => ["13"; 2],
        "suspended-fourth" => ["sus4"; 2],
        "suspended-second" => ["sus2"; 2],
        "major-sixth" => ["6"; 2],
        "power" => ["5"; 2],
        s => [s; 2],
    };
    let kind = if symbols {
        kind[1]
    } else {
        k.attribute("text").unwrap_or(kind[0])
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
    if !text(n, "bass-step").is_empty() {
        s.push('/');
        s.push_str(&name("bass-step", "bass-alter"));
    }
    s
}

pub fn read(
    n: Node,
    b: &mut Bar,
    staff: usize,
    time: u32,
    octave: &mut f32,
    frames: &mut Vec<(String, Vec<i16>)>,
) {
    let mut add =
        |kind: &str, s: String, below| b.marks.push(Mark::new(staff, time, kind, s, below));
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
        let stack = n
            .children()
            .filter(|e| e.has_tag_name("figure"))
            .map(|f| {
                format!(
                    "{}{}{}",
                    sign(text(f, "prefix")),
                    text(f, "figure-number"),
                    sign(text(f, "suffix"))
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        add("figures", stack, true);
        return;
    }
    if n.has_tag_name("harmony") {
        let name = harmony(n, None);
        if let Ok(count @ 2..=12) = text(n, "frame-strings").parse::<usize>() {
            let mut frets = vec![-1; count];
            for h in n.descendants().filter(|a| a.has_tag_name("frame-note")) {
                let k = text(h, "string").parse().unwrap_or(0);
                if (1..=count).contains(&k) {
                    frets[count - k] = text(h, "fret").parse().unwrap_or(-1);
                }
            }
            let frame = (name.clone(), frets);
            if !frames.contains(&frame) {
                frames.push(frame);
            }
        }
        let label = n
            .children()
            .filter(|c| c.is_comment())
            .find_map(|c| c.text()?.strip_prefix("ss-nashville "))
            .map(str::to_owned);
        let implied = n.attribute("type") == Some("implied");
        b.marks.push(Mark {
            dx: 0.,
            staff,
            time,
            kind: if implied { "implied" } else { "harmony" }.into(),
            // An explicit Nashville label overrides both views.
            nashville: label.is_none().then(|| harmony(n, Some(b.staves[staff]))),
            text: label.unwrap_or(name),
            below: false,
        });
        return;
    }
    let mut words = String::new();
    for e in n
        .children()
        .filter(|e| e.has_tag_name("direction-type"))
        .flat_map(|e| e.children().filter(Node::is_element))
    {
        let kind = e.tag_name().name();
        let ty = e.attribute("type").unwrap_or("");
        let below = n
            .attribute("placement")
            .map_or(matches!(kind, "pedal" | "wedge" | "dynamics"), |p| {
                p == "below"
            });
        let s = match kind {
            "words" => {
                words.push_str(e.text().unwrap_or(""));
                continue;
            }
            "rehearsal" => plain(e.text().unwrap_or("")),
            "coda" | "segno" => String::new(),
            "metronome" => tempo(e),
            "dynamics" => {
                let Some(d) = e.first_element_child() else {
                    continue;
                };
                if d.has_tag_name("other-dynamics") {
                    add("words", plain(d.text().unwrap_or("")), below);
                    continue;
                }
                d.tag_name().name().into()
            }
            "wedge" | "pedal" => ty.into(),
            "octave-shift" => {
                let oct = if e.attribute("size") == Some("15") {
                    2.
                } else {
                    1.
                };
                *octave = match ty {
                    "up" => -3.5 * oct,
                    "down" => 3.5 * oct,
                    "stop" => 0.,
                    _ => continue,
                };
                match ty {
                    "up" if oct == 2. => "15mb",
                    "down" if oct == 2. => "15ma",
                    "up" => "8vb",
                    "down" => "8va",
                    _ => "stop",
                }
                .into()
            }
            _ => continue,
        };
        add(kind, s, below);
    }
    if !words.is_empty() {
        add(
            "words",
            plain(&words),
            n.attribute("placement") == Some("below"),
        );
    }
}

// Half-space bins keep distant notes from pushing an entire staff apart.
#[derive(Default)]
pub struct Sky(BTreeMap<i32, (f32, f32)>);
impl Sky {
    pub fn include(&mut self, items: &[Item]) {
        for item in items {
            let [l, t, r, b] = item.bounds();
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
            .map(|(x, v)| self.0.get(x).map_or(4., |w| w.1) - v.0 + 2.)
            .fold(9., f32::max)
    }
}

// A dynamic uses music glyphs only if we can set the entire marking.
fn dynamic_glyph(c: char) -> Option<(u16, f32)> {
    let code = 0xe520 + "pmfrsz".find(c)? as u16;
    Some((code, font::glyph(code).0 * 0.9))
}

pub type Lines = BTreeMap<String, (String, bool, f32)>;
impl Page {
    pub(super) fn caption(&mut self, x: f32, y: f32, text: &str, size: f32, role: &'static str) {
        let size = if self.large_print && !matches!(role, "label" | "") {
            size.max(1.85)
        } else {
            size
        };
        if text.chars().any(|c| symbol(c).is_some()) {
            let w = runs(text, size, |_, _| {});
            self.inline(x - w / 2., y, text, size, role);
        } else {
            self.text(x, y, text, size, role);
        }
    }

    fn inline(&mut self, x: f32, y: f32, s: &str, size: f32, role: &'static str) {
        runs(s, size, |offset, run| match run {
            Run::Words(words) => self.text(x + offset, y, words, size, role),
            Run::Sign(code, scale) => {
                let baseline = if code < 0xeca0 { y - scale } else { y };
                self.glyph(x + offset, baseline, code, scale, "");
            }
        });
    }

    pub(super) fn directions(
        &mut self,
        sky: &mut Sky,
        mut marks: Vec<(f32, &Mark)>,
        open: &mut Lines,
        left: f32,
        right: f32,
    ) {
        for (_, _, x) in open.values_mut() {
            *x = left;
        }
        // Set chord names on one baseline before stacking tempo and rehearsal marks.
        marks.sort_by_key(|(_, m)| !matches!(m.kind.as_str(), "harmony" | "implied" | "effect"));
        let harmony_y = sky.edge(left, right, false) - 1.;
        let mut spans = vec![];
        for (cx, m) in marks {
            let s = &m.text;
            let start = self.items.len();
            let dynamic_width = if m.kind == "dynamics" && !s.is_empty() {
                s.chars().try_fold(0., |w, c| Some(w + dynamic_glyph(c)?.1))
            } else {
                None
            };
            let w = dynamic_width
                .unwrap_or_else(|| m.width(if self.large_print { 1.85 } else { 1.75 }).max(2.));
            let x = cx.min(right - w / 2.).max(left + w / 2.);
            let below = match m.kind.as_str() {
                "dynamics" if self.large_print => true,
                "fingering" if self.large_print => false,
                _ => m.below,
            };
            let y = sky.edge(x - w / 2., x + w / 2., below) + if below { 2. } else { -1. };
            match m.kind.as_str() {
                "figures" => {
                    for (i, line) in s.lines().enumerate() {
                        self.caption(
                            cx,
                            y + i as f32 * if self.large_print { 2.6 } else { 2. },
                            line,
                            1.5,
                            "figures",
                        );
                    }
                }
                "wind" => self.caption(cx, y, s, 1.4, "wind"),
                "name" => self.caption(cx, y, s, 1.4, "name"),
                "harmony" => self.caption(x, harmony_y, s, 1.7, "harm"),
                "implied" => self.caption(x, harmony_y, s, 1.7, "harm implied"),
                "effect" => self.caption(x, y, s, 1.55, "technique"),
                "fingering" => self.caption(x, y, s, 1.4, "fing"),
                "wedge" | "pedal" | "octave-shift" => {
                    if let Some(line) = open.remove(&m.kind) {
                        spans.push((line, cx));
                    }
                    if s != "stop" {
                        open.insert(
                            m.kind.clone(),
                            (
                                if m.kind == "pedal" {
                                    "Ped.".into()
                                } else {
                                    s.clone()
                                },
                                m.below,
                                cx,
                            ),
                        );
                    }
                }
                "segno" | "coda" => self.glyph(
                    x - 1.,
                    y - 0.8,
                    if m.kind == "segno" { 0xe047 } else { 0xe048 },
                    0.8,
                    "",
                ),
                "words" | "metronome" | "rehearsal" => {
                    let size = if self.large_print { 1.85 } else { 1.7 };
                    let room = (right - left).max(1.);
                    let lines = spacing::wrap(s, size, room);
                    let step = size * 1.8;
                    let mut y = if below {
                        y + size
                    } else {
                        y - lines.len().saturating_sub(1) as f32 * step
                    };
                    for line in lines {
                        let width = runs(&line, size, |_, _| {});
                        let scale = (room / width).min(1.);
                        let start = (cx - width * scale / 2.)
                            .min(right - width * scale)
                            .max(left);
                        self.inline(start, y, &line, size * scale, "");
                        y += step;
                    }
                }
                "dynamics" if dynamic_width.is_some() => {
                    let mut a = x - w / 2.;
                    for (code, advance) in s.chars().filter_map(dynamic_glyph) {
                        self.glyph(a, y, code, 0.9, "");
                        a += advance;
                    }
                }
                _ => self.label(x, y, s, 1.7),
            }
            sky.include(&self.items[start..]);
        }
        spans.extend(open.values().cloned().map(|line| (line, right)));
        for ((s, below, x), end) in spans {
            if end <= x {
                continue;
            }
            let y = sky.edge(x, end, below) + if below { 1.45 } else { -1.45 };
            let start = self.items.len();
            if s == "crescendo" || s == "diminuendo" {
                for h in [-0.55, 0.55] {
                    let a = if s == "crescendo" { 0. } else { h };
                    self.line(x, y + a, end - x, h - 2. * a, 0.13);
                }
            } else {
                self.label(x + 1.6, y + 0.5, &s, 1.4);
                let mut a = x + 3.6;
                while a < end {
                    self.line(a, y, (end - a).min(0.9), 0., 0.12);
                    a += 1.5;
                }
                self.line(end, y, 0., if below { -0.7 } else { 0.7 }, 0.12);
            }
            sky.include(&self.items[start..]);
        }
    }
}
