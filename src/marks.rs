use super::{musicxml::text, spacing::text_width, *};
use roxmltree::Node;
use std::collections::BTreeMap;

impl Mark {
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
    let acc = |tag| match text(n, tag) {
        "-1" => "♭",
        "1" => "♯",
        _ => "",
    };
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
        if let Some(staff) = numbers
            && let Some(i) = "CDEFGAB".find(step).filter(|_| step.len() == 1)
        {
            return staff.degree(
                i,
                text(n, alter).parse::<i8>().unwrap_or(0).clamp(-2, 2) * 2,
                true,
            );
        }
        format!("{step}{}", acc(alter))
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
    let mut add = |kind: &str, s: String, below| {
        b.marks.push(Mark {
            staff,
            time,
            kind: kind.into(),
            text: s,
            nashville: None,
            below,
        })
    };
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
            "words" | "rehearsal" => e.text().unwrap_or("").to_string(),
            "coda" | "segno" => String::new(),
            "metronome" => format!(
                "{}{} = {}",
                match text(e, "beat-unit") {
                    "half" => "𝅗𝅥",
                    "eighth" => "♪",
                    _ => "♩",
                },
                if e.descendants().any(|d| d.has_tag_name("beat-unit-dot")) {
                    "·"
                } else {
                    ""
                },
                text(e, "per-minute")
            ),
            "dynamics" => e
                .first_element_child()
                .map(|c| c.tag_name().name())
                .unwrap_or("")
                .to_string(),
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
                "metronome" => {
                    let code = match s.chars().next() {
                        Some('𝅗𝅥') => 0xeca3,
                        Some('♪') => 0xeca7,
                        _ => 0xeca5,
                    };
                    self.glyph(x - w / 2., y, code, 0.65, "");
                    self.label(x + 0.5, y, &s.chars().skip(1).collect::<String>(), 1.6);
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
