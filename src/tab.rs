use super::{musicxml::text, *};
use roxmltree::Node;

pub const GAP: f32 = 1.6;
pub fn half_width(s: &str) -> f32 {
    s.chars().count() as f32 * 0.55 + 0.2
}
impl Page {
    // Leave real gaps instead of painting white boxes over the strings.
    pub(super) fn strings(&mut self, staff: Staff, left: f32, right: f32) {
        for line in 0..staff.strings {
            let y = line as f32 * GAP;
            let mut gaps: Vec<_> = self
                .items
                .iter()
                .filter(|i| i.y == y && matches!(i.shape, Shape::Fret { .. }))
                .map(Item::bounds)
                .collect();
            gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut start = left;
            for [a, _, b, _] in gaps {
                if a > start {
                    self.line(start, y, a - start, 0., 0.1);
                }
                start = start.max(b);
            }
            if start < right {
                self.line(start, y, right - start, 0., 0.1);
            }
        }
    }
    pub(super) fn tab_note(
        &mut self,
        n: &Note,
        x: f32,
        s: Staff,
        next: Option<(f32, u16)>,
        carry: &mut layout::Carry,
    ) {
        for h in &n.heads {
            if let Some(text) = &h.fret {
                let string = (h.y / GAP).round() as i16;
                let key = (n.voice, Some(string));
                let x = x + h.dx;
                let half = half_width(text);
                let (left, right) = (x - half, x + half);
                let fret = text.parse().unwrap_or(0);
                if let Some((from, previous)) = carry.frets.insert((n.voice, string), (right, fret))
                    && h.slide
                    && left > from
                {
                    let dy = if fret > previous { -0.84 } else { 0.84 };
                    self.line(from, h.y - dy / 2., left - from, dy, 0.14);
                }
                if h.tie.1
                    && let Some((from, y, rise)) = carry.arcs.remove(&key)
                {
                    self.arc(from, y, left, y, rise);
                }
                if h.tie.0 {
                    carry.arcs.insert(key, (right, h.y - 0.35, -0.7));
                }
                self.items.push(Item {
                    x,
                    y: h.y,
                    shape: Shape::Fret {
                        text: text.clone(),
                        id: h.id.clone(),
                    },
                });
            }
        }
        for (k, &g) in n.marks.iter().enumerate() {
            self.glyph(x - font::glyph(g).0 / 2., -1.3 - k as f32 * 1.8, g, 1., "");
        }
        if s.paired {
            return;
        }
        let base = s.height() + 1.;
        if n.heads.is_empty() {
            self.glyph(
                x - font::glyph(n.rest()).0 * 0.85 / 2.,
                base + 1.,
                n.rest(),
                0.85,
                &n.id,
            );
        } else if n.value > 0 {
            self.line(x, base, 0., if n.value == 1 { 1.2 } else { 2.4 }, 0.13);
            if n.value >= 3 {
                if let Some((end, value)) = next {
                    for k in 3..=n.value.min(value) {
                        self.line(x, base + 2.2 - (k - 3) as f32 * 0.65, end - x, 0., 0.42);
                    }
                } else if n.beam.is_empty() {
                    self.glyph(x - font::STEM / 2., base + 2.4, n.flag(false), 0.7, "");
                }
            }
        }
        for k in 0..n.dots {
            self.items.push(Item {
                x: x + 0.65 + k as f32 * 0.5,
                y: base + 0.7,
                shape: Shape::Dot,
            });
        }
        self.label(x, base + 4., &n.tuplet, 1.4);
    }
}
impl Staff {
    pub fn height(self) -> f32 {
        if self.strings == 0 {
            f32::from(self.lines - 1)
        } else {
            (self.strings - 1) as f32 * GAP
        }
    }
}

// String 1 is the top line. Missing positions are never interpreted as open strings.
pub fn fret(n: Node, s: Staff) -> Result<Head, String> {
    let string = text(n, "string")
        .parse::<u8>()
        .ok()
        .filter(|v| (1..=s.strings).contains(v))
        .ok_or("missing TAB string")?;
    let f = text(n, "fret");
    let dead = text(n, "notehead") == "x" || n.children().any(|c| c.has_tag_name("unpitched"));
    let ghost = n
        .children()
        .any(|c| c.has_tag_name("notehead") && c.attribute("parentheses") == Some("yes"));
    let label = if dead {
        "x".into()
    } else if f.is_empty() {
        "?".into()
    } else if n.descendants().any(|c| c.has_tag_name("harmonic")) {
        format!("<{f}>")
    } else if ghost {
        format!("({f})")
    } else {
        f.into()
    };
    Ok(Head {
        pitch: None,
        color: None,
        id: n.attribute("id").unwrap_or("").into(),
        y: (string - 1) as f32 * GAP,
        fret: Some(label),
        slide: n
            .descendants()
            .any(|c| c.has_tag_name("slide") && c.attribute("type") == Some("stop")),
        tie: musicxml::span(n, &["tied", "tie", "hammer-on", "pull-off"]),
        accidental: None,
        dx: 0.,
        accidental_x: 0.,
        symbol: None,
    })
}

pub fn unpitched(n: Node, key: Option<u8>) -> Head {
    // Prefer explicit MusicXML positions. Guitar Pro supplies a GM key instead.
    let y = match (
        "CDEFGAB".find(text(n, "display-step")),
        text(n, "display-octave").parse::<u8>(),
    ) {
        (Some(step), Ok(o)) => (38. - 7. * o as f32 - step as f32) / 2.,
        _ => match key {
            Some(35 | 36) => 3.5,
            Some(37..=40) => 1.5,
            Some(41 | 43) => 3.,
            Some(45 | 47) => 2.,
            Some(48 | 50) => 1.,
            Some(44) => 4.5,
            Some(42 | 46) => -0.5,
            Some(49..=59) => -1.,
            _ => 2.,
        },
    };
    let cymbal = matches!(key, Some(42 | 44 | 46 | 49 | 51..=59));
    Head {
        pitch: None,
        color: None,
        id: n.attribute("id").unwrap_or("").into(),
        y,
        fret: None,
        slide: false,
        tie: (false, false),
        accidental: None,
        dx: 0.,
        accidental_x: 0.,
        symbol: cymbal.then_some(0xe0a9),
    }
}

pub fn effects(n: Node, b: &mut Bar, staff: usize, time: u32) {
    let mut level = 0.;
    let mut bends = vec![];
    for e in n.descendants().filter(Node::is_element) {
        let start = e.attribute("type") == Some("start");
        let label = match e.tag_name().name() {
            "hammer-on" if start => "H",
            "pull-off" if start => "P",
            "slide" if start => "sl.",
            "scoop" | "doit" => "/",
            "plop" | "falloff" => "\\",
            "tap" if e.attribute("hand") == Some("left") => "Ⓣ",
            "tap" => "T",
            "wavy-line" if start => "∿∿",
            "tied" if e.attribute("type") == Some("let-ring") => "let ring",
            "fingering" => {
                b.marks.push(Mark {
                    staff,
                    time,
                    kind: "fingering".into(),
                    nashville: None,
                    text: e.text().unwrap_or("").into(),
                    below: e.attribute("placement") == Some("below"),
                });
                continue;
            }
            "other-technical" | "pluck" => e.text().unwrap_or(""),
            "tremolo" => match e.text() {
                Some("1") => "/",
                Some("2") => "//",
                _ => "///",
            },
            "arpeggiate" => {
                if e.attribute("direction") == Some("down") {
                    "↓"
                } else {
                    "↑"
                }
            }
            "bend" => {
                let delta = text(e, "bend-alter").parse::<f32>().unwrap_or(0.) / 2.;
                let pre = e.children().any(|a| a.has_tag_name("pre-bend"));
                let bar = e.children().any(|a| a.has_tag_name("with-bar"));
                let prev = level;
                level = if pre {
                    delta.abs()
                } else if bar {
                    delta
                } else {
                    level + delta
                };
                let amount = match level.abs() {
                    0. => "R".into(),
                    0.25 => "¼".into(),
                    0.5 => "½".into(),
                    1. => "full".into(),
                    1.5 => "1½".into(),
                    v => v.to_string(),
                };
                let prefix = if pre {
                    "PB "
                } else if bar {
                    "w/bar "
                } else {
                    ""
                };
                bends.push(format!(
                    "{prefix}{}{amount}",
                    if level < prev { "↓" } else { "↑" }
                ));
                continue;
            }
            _ => continue,
        };
        add(b, staff, time, label);
    }
    if !bends.is_empty() {
        add(b, staff, time, &bends.join(" "));
    }
}
fn add(b: &mut Bar, staff: usize, time: u32, label: &str) {
    if !label.is_empty()
        && !b
            .marks
            .iter()
            .any(|m| m.staff == staff && m.time == time && m.text == label)
    {
        b.marks.push(Mark {
            staff,
            time,
            kind: "effect".into(),
            nashville: None,
            text: label.into(),
            below: false,
        });
    }
}
