use super::{
    musicxml::{children, has, parsed, text, visible},
    *,
};
use roxmltree::Node;

pub const GAP: f32 = 1.84;
pub const BEND: f32 = 1.5; // width of one bend
pub fn half_width(s: &str) -> f32 {
    s.chars().count() as f32 * 0.55 + 0.04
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
                    self.line(start, y, a - start, 0., font::STAFFLINE);
                }
                start = start.max(b);
            }
            if start < right {
                self.line(start, y, right - start, 0., font::STAFFLINE);
            }
        }
    }
    pub(super) fn tab_note(
        &mut self,
        n: &Note,
        x: f32,
        s: Staff,
        beamed: bool,
        carry: &mut layout::Carry,
    ) {
        for h in &n.heads {
            if let Some(text) = &h.fret {
                let string = (h.y / GAP).round() as i16;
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
                if let Some(tie) = h.tie.1
                    && let Some((from, y, rise)) = carry.close(tie, left, h.y - 0.33)
                {
                    self.arc(from, y, left, y, rise);
                }
                if let Some(tie) = h.tie.0 {
                    carry.open(tie, right, h.y - 0.33, -0.7);
                }
                self.bends(&h.bends, right + 0.15, h.y);
                let (text, id) = (text.clone(), h.id.clone());
                self.put(x, h.y, Shape::Fret { text, id });
            }
        }
        for (k, &(g, _)) in n.marks.iter().enumerate() {
            self.glyph(
                x - font::glyph(g).0 / 2.,
                -1.19 - k as f32 * 1.07,
                g,
                1.,
                "",
            );
        }
        if s.paired {
            return;
        }
        let base = s.height() + 1.24;
        let mut dot = x + 1.3;
        if n.heads.is_empty() {
            let left = x - font::glyph(n.rest()).0 * 0.98 / 2.;
            self.glyph(left, base + 1., n.rest(), 0.98, &n.id);
        } else if n.has_stem() {
            self.line(x, base, 0., if n.value == 1 { 1.2 } else { 1.98 }, 0.13);
            if n.value >= 3 && !beamed {
                let flag = n.flag(false);
                self.glyph(x - font::STEM / 2., base + 1.98, flag, 0.7, "");
                dot += font::glyph(flag).0 * 0.7;
            }
        }
        for k in 0..n.dots {
            self.put(dot + k as f32 * 0.98, base + 0.7, Shape::Dot);
        }
    }

    // Draw each bend as an arrow from the string to its height above the staff.
    fn bends(&mut self, bends: &[Bend], mut x: f32, string: f32) {
        let mut y = string;
        for (i, b) in bends.iter().enumerate() {
            let (start, end) = (y, x + BEND - 0.3);
            if b.bar {
                // The bar's path dips below its resting height or rises above it.
                let height = |v: f32| -1.6 - 0.7 * f32::from((v > 0.) as i8 - (v < 0.) as i8);
                let from = if i == 0 { 0. } else { bends[i - 1].to };
                self.line(x, height(from), end - x, height(b.to) - height(from), 0.15);
                let name = if i == 0 { "w/bar " } else { "" };
                let sign = if b.to < 0. { "−" } else { "" };
                if b.to != 0. {
                    self.label(end, -3., &format!("{name}{sign}{}", amount(b.to)), 1.3);
                }
                x = end;
                continue;
            }
            y = if b.to > 0. { -1.6 } else { string };
            if b.pre {
                self.line(end, start - 0.8, 0., y - start + 0.8, 0.17);
            } else {
                let bend = (end, start + (y - start) * 0.3);
                self.curve([(x, start), (end - 0.2, start), bend, (end, y)], 8, 1.);
            }
            let tick = if y < start { 0.6 } else { -0.6 };
            for dx in [-0.35, 0.35] {
                self.line(end, y, dx, tick, 0.17);
            }
            if y < start {
                self.label(end, y - 0.4, &amount(b.to), 1.3);
            }
            x = end;
        }
    }
}
fn amount(tones: f32) -> String {
    match tones.abs() {
        0.25 => "¼".into(),
        0.5 => "½".into(),
        1. => "full".into(),
        1.5 => "1½".into(),
        v => v.to_string(),
    }
}

fn read_bends(n: Node) -> Vec<Bend> {
    let mut level = 0_f32;
    let bends = visible(n).filter(|e| e.has_tag_name("bend"));
    bends
        .map(|e| {
            let delta = parsed::<f32>(e, "bend-alter").unwrap_or(0.) / 2.;
            let (pre, bar) = (has(e, "pre-bend"), has(e, "with-bar"));
            level = match (pre, bar, has(e, "release")) {
                (true, ..) => delta.abs(),
                (_, true, _) => delta,
                (.., true) if delta == 0. => 0.,
                (.., true) => (level - delta.abs()).max(0.),
                _ => level + delta,
            };
            let to = level;
            Bend { to, pre, bar }
        })
        .collect()
}
impl Staff {
    // The printed height, on a staff that may be small.
    pub fn depth(self) -> f32 {
        self.height() * self.size
    }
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
    // Prefer a visible position to a hidden one.
    let place = |tag: &str| {
        let shown = visible(n).find(|e| e.has_tag_name(tag));
        shown.map_or(text(n, tag), |e| e.text().unwrap_or("").trim())
    };
    let string = place("string")
        .parse::<u8>()
        .ok()
        .filter(|v| (1..=s.strings).contains(v))
        .ok_or("missing TAB string")?;
    let ghost = children(n, "notehead").any(|c| c.attribute("parentheses") == Some("yes"));
    let label = match place("fret") {
        _ if text(n, "notehead") == "x" || has(n, "unpitched") => "x".into(),
        "" => "?".into(),
        f if visible(n).any(|e| e.has_tag_name("harmonic")) => format!("<{f}>"),
        f if ghost => format!("({f})"),
        f => f.into(),
    };
    Ok(Head {
        y: (string - 1) as f32 * GAP,
        fret: Some(label),
        bends: read_bends(n),
        slide: musicxml::span(n, &["slide"]).1,
        ..Head::default()
    })
}

pub fn unpitched(n: Node, key: Option<u8>) -> Head {
    // Prefer explicit MusicXML positions. Guitar Pro supplies a GM key instead.
    let step = musicxml::step_index(text(n, "display-step"));
    let y = match (step, parsed::<u8>(n, "display-octave")) {
        (Ok(step), Some(o)) => (38. - 7. * o as f32 - step as f32) / 2.,
        _ => match key {
            Some(35 | 36) => 3.5,
            Some(37..=40) => 1.5,
            Some(41 | 43) => 3.,
            Some(48 | 50) => 1.,
            Some(44) => 4.5,
            Some(42 | 46) => -0.5,
            Some(49..=59) => -1.,
            _ => 2.,
        },
    };
    let cymbal = matches!(key, Some(42 | 44 | 46 | 49 | 51..=59));
    Head {
        y,
        symbol: cymbal.then_some(0xe0a9),
        ..Head::default()
    }
}

pub fn finger(e: Node, b: &mut Bar, staff: usize, time: u32) {
    let text = e.text().unwrap_or("").trim();
    if e.has_tag_name("pluck") {
        add(b, staff, time, text);
    } else {
        let below = e.attribute("placement") == Some("below");
        b.mark(staff, time, "fingering", text, below);
    }
}

// In a part with notation and TAB, the TAB shows the techniques, and the fingerings of both wait
// for the end of the bar.
pub fn effects(n: Node, b: &mut Bar, staff: usize, time: u32, paired: bool) {
    let tab = b.staves[staff].strings > 0;
    for e in visible(n) {
        let start = e.attribute("type") == Some("start");
        let label = match e.tag_name().name() {
            "fingering" | "pluck" => {
                if !paired {
                    finger(e, b, staff, time);
                }
                continue;
            }
            _ if paired && !tab => continue,
            "hammer-on" if start => "H",
            "pull-off" if start => "P",
            "slide" if start && tab => "sl.",
            "tap" if e.attribute("hand") == Some("left") => "Ⓣ",
            "tap" => "T",
            "tied" if tab && e.attribute("type") == Some("let-ring") => "let ring",
            "string" if tab => continue,
            // Circle a string number outside TAB.
            "string" => {
                let number = parsed(e, "string").filter(|i| (1..=12).contains(i));
                if let Some(c) = number.and_then(|i: u32| char::from_u32(0x245f + i)) {
                    let below = e.attribute("placement") == Some("below");
                    b.mark(staff, time, "fingering", &c.to_string(), below);
                }
                continue;
            }
            "other-technical" | "other-articulation" | "other-ornament" | "handbell" => {
                add(b, staff, time, &marks::other(e));
                continue;
            }
            "hole" => match text(e, "hole-closed") {
                "no" => "○",
                "half" => "◐",
                _ => "●",
            },
            "arrow" => match text(e, "arrow-direction") {
                "left" => "←",
                "right" => "→",
                "down" => "↓",
                "northwest" => "↖",
                "northeast" => "↗",
                "southeast" => "↘",
                "southwest" => "↙",
                "left right" => "↔",
                "up down" => "↕",
                _ => "↑",
            },
            "artificial" if tab => "A.H.",
            "tremolo" if tab => match e.text() {
                Some("1") => "/",
                Some("2") => "//",
                _ => "///",
            },
            "arpeggiate" if tab && e.attribute("direction") == Some("down") => "↓",
            "arpeggiate" if tab => "↑",
            _ => continue,
        };
        add(b, staff, time, label);
    }
    if tab || paired {
        return;
    }
    // Spell out bends beside standard notation.
    let mut level = 0.;
    let mut names = vec![];
    for Bend { to, pre, bar } in read_bends(n) {
        let name = if to == 0. { "R".into() } else { amount(to) };
        let prefix = match (pre, bar) {
            (true, _) => "PB ",
            (_, true) => "w/bar ",
            _ => "",
        };
        let arrow = if to < level { "↓" } else { "↑" };
        names.push(format!("{prefix}{arrow}{name}"));
        level = to;
    }
    add(b, staff, time, &names.join(" "));
}
fn add(b: &mut Bar, staff: usize, time: u32, label: &str) {
    let same = |m: &Mark| m.staff == staff && m.time == time && m.text == label;
    if !label.is_empty() && !b.marks.iter().any(same) {
        b.mark(staff, time, "effect", label, false);
    }
}
