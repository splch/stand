use super::{
    marks::{Lines, Sky},
    spacing::{stem_x, text_width},
    *,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

impl Staff {
    // Diatonic steps from C0 to the top line. Notes and key signatures share this origin.
    pub(super) fn top_pitch(self) -> i16 {
        self.pitch + 2 * (i16::from(self.lines) - i16::from(self.line))
    }

    pub fn clef_y(self) -> f32 {
        if self.clef == 0xe069 {
            self.height() / 2.
        } else {
            f32::from(self.lines) - f32::from(self.line)
        }
    }

    // Use the same advances to measure and draw the clef and key signature.
    pub(super) fn prefix(self, mut draw: impl FnMut(f32, f32, u16)) -> f32 {
        if self.chart() {
            return 0.;
        }
        if self.mode == NotationMode::Jianpu {
            return 5.5;
        }
        if self.strings > 0 {
            if self.hide_clef {
                return 0.;
            }
            draw(0.57, self.height() / 2., self.clef);
            return 1.59 + font::glyph(self.clef).0;
        }
        let mut x = 0.62;
        if !self.hide_clef {
            draw(x, self.clef_y(), self.clef);
            x += font::glyph(self.clef).0 + 0.65;
        }
        if self.hide_key {
            return x;
        }
        let mut accidental = |y, code| {
            draw(x, y, code);
            x += font::glyph(code).0 + spacing::ACCIDENTAL_GAP;
        };
        let top = self.top_pitch().rem_euclid(7);
        for (i, alteration) in self.custom.into_iter().enumerate() {
            if let Some(value) = alteration {
                let y = f32::from((top - i as i16).rem_euclid(7)) / 2.;
                accidental(y, musicxml::accidental(value));
            }
        }
        let (code, steps) = if self.key < 0 {
            (0xe260, [2., 0.5, 2.5, 1., 3., 1.5, 3.5])
        } else {
            (0xe262, [0., 1.5, -0.5, 1., 2.5, 0.5, 2.])
        };
        // The patterns above assume F (step 3) on the top line of a treble staff.
        let shift = f32::from(top - 3) / 2.;
        for y in steps.into_iter().take(self.key.unsigned_abs() as usize) {
            let mut y = y + shift;
            if y < -0.5 || y > self.height() + 0.5 {
                y = y.rem_euclid(3.5);
            }
            accidental(y, code);
        }
        x + 0.25
    }

    // Draw the next bar's new key, or naturals when it has none.
    pub(super) fn new_key(self, next: Staff, mut draw: impl FnMut(f32, f32, u16)) -> f32 {
        let hidden = next.hide_key || next.strings > 0 || self.mode != next.mode;
        if hidden || next.chart() || (self.key, self.custom) == (next.key, next.custom) {
            return 0.;
        }
        let cancel = next.key == 0 && next.custom == [None; 7];
        let Staff { key, custom, .. } = if cancel { self } else { next };
        let signs = Staff {
            hide_clef: true,
            key,
            custom,
            ..next
        };
        signs.prefix(|x, y, code| draw(x, y, if cancel { 0xe261 } else { code }))
    }
}

impl Item {
    /// Conservative ink bounds in staff spaces: `[left, top, right, bottom]`.
    pub fn bounds(&self) -> [f32; 4] {
        let [l, t, r, b] = match &self.shape {
            Shape::Glyph { code, scale, .. } => {
                let [l, t, r, b] = font::glyph(*code).2;
                let wide = across(*code, *scale);
                [l * wide, t * scale, r * wide, b * scale]
            }
            Shape::Line { dx, dy, weight } => {
                let h = weight / 2.;
                [
                    dx.min(0.) - h,
                    dy.min(0.) - h,
                    dx.max(0.) + h,
                    dy.max(0.) + h,
                ]
            }
            Shape::Digit { text, .. } => {
                let w = text_width(text, 2.) / 2.;
                [-w, -0.8, w, 0.8]
            }
            Shape::Fret { text, .. } => {
                let w = tab::half_width(text);
                [-w, -0.7, w, 0.7]
            }
            Shape::Text { text, size, .. } => {
                let w = text_width(text, *size) / 2.;
                [-w, -size, w, size * 0.28]
            }
            Shape::Arc { width, rise, dy } => [
                0.,
                dy.min(0.) + rise.min(0.) * 0.75 - 0.2,
                *width,
                dy.max(0.) + rise.max(0.) * 0.75 + 0.2,
            ],
            Shape::Dot => [-0.22, -0.22, 0.22, 0.22],
        };
        [self.x + l, self.y + t, self.x + r, self.y + b]
    }
    // Cut curves and slanted lines into short boxes so that marks can nest beside them.
    pub(super) fn pieces(&self) -> Vec<[f32; 4]> {
        let (width, dy, rise, half) = match self.shape {
            Shape::Arc { width, rise, dy } => (width, dy, rise, 0.12),
            Shape::Line { dx, dy, weight } if dx * dy != 0. => (dx, dy, 0., weight / 2.),
            _ => return vec![self.bounds()],
        };
        let count = width.abs().ceil().clamp(1., 256.);
        let ease = |t: f32| if rise == 0. { t } else { (3. - 2. * t) * t * t };
        let y = |t: f32| self.y + 3. * t * (1. - t) * rise + ease(t) * dy;
        let piece = |k| {
            let (s, t) = (k as f32 / count, (k + 1) as f32 / count);
            let (a, b) = (self.x + s * width, self.x + t * width);
            // The top of the arch can lie inside a piece.
            let middle = y((s + t) / 2.);
            [
                a.min(b),
                y(s).min(y(t)).min(middle) - half,
                a.max(b),
                y(s).max(y(t)).max(middle) + half,
            ]
        };
        (0..count as usize).map(piece).collect()
    }
}
impl Page {
    pub(super) fn put(&mut self, x: f32, y: f32, shape: Shape) {
        self.items.push(Item { x, y, shape });
    }
    pub(super) fn pick(&self, normal: f32, large: f32) -> f32 {
        if self.large_print { large } else { normal }
    }
    pub(super) fn line(&mut self, x: f32, y: f32, dx: f32, dy: f32, weight: f32) {
        let weight = self.pick(weight, weight.max(0.19));
        self.put(x, y, Shape::Line { dx, dy, weight });
    }
    pub(super) fn glyph(&mut self, x: f32, y: f32, code: u16, scale: f32, id: &str) {
        let (id, color) = (id.into(), None);
        self.put(
            x,
            y,
            Shape::Glyph {
                code,
                color,
                scale,
                id,
            },
        );
    }
    pub(super) fn label(&mut self, x: f32, y: f32, text: &str, size: f32) {
        self.caption(x, y, text, size, "");
    }
    pub(super) fn text(&mut self, x: f32, y: f32, text: &str, size: f32, role: &'static str) {
        if !text.is_empty() {
            let text = text.into();
            self.put(x, y, Shape::Text { text, size, role });
        }
    }
    pub(super) fn arc(&mut self, x: f32, y: f32, end: f32, to: f32, rise: f32) {
        if end > x {
            let (width, dy) = (end - x, to - y);
            self.put(x, y, Shape::Arc { width, rise, dy });
        }
    }
    // Arch a slur over the ink between its ends, then move it out if it is still too low.
    fn slur(&mut self, notes: usize, [x, y, end, to]: [f32; 4], rise: f32, dashed: bool) {
        // A tie stays between its two heads.
        if rise.abs() <= 0.7 {
            return self.arc(x, y, end, to, rise);
        }
        let (width, dir) = (end - x, rise.signum());
        let outer = |b: [f32; 4]| if dir < 0. { -b[1] } else { b[3] };
        let ink: Vec<_> = self.items[notes..]
            .iter()
            .filter(|i| !matches!(i.shape, Shape::Arc { .. }))
            .map(Item::bounds)
            .filter(|b| b[2] > x + 0.7 && b[0] < end - 0.7)
            .collect();
        let steps = (width * 4.).clamp(32., 1024.) as usize;
        let needs: Vec<_> = (1..steps)
            .filter_map(|k| {
                let t = k as f32 / steps as f32;
                let (near, far) = (3. * t * (1. - t) * (1. - t), 3. * t * t * (1. - t));
                let at = x + width * (near / 4. + far * 0.75 + t * t * t);
                let low = dir * (y + (to - y) * (far + t * t * t));
                let over = ink.iter().filter(|b| b[0] - 0.13 < at && at < b[2] + 0.13);
                let top = over.map(|&b| outer(b)).reduce(f32::max)?;
                Some((near + far, top + 0.68 - low))
            })
            .collect();
        let steep = needs.iter().map(|(arch, need)| need / arch);
        let steep = steep.fold(rise.abs(), f32::max);
        let rise = steep.min((width / 4.).max(rise.abs()));
        let shift = needs.iter().map(|(arch, need)| need - arch * rise);
        let shift = dir * shift.fold(0., f32::max).min(2.59);
        let (y, to, rise) = (y + shift, to + shift, dir * rise);
        if dashed && width > 0. {
            let handles = [(x + width / 4., y + rise), (end - width / 4., to + rise)];
            let count = (width / 1.2).clamp(3., 64.) as usize;
            self.curve([(x, y), handles[0], handles[1], (end, to)], count, 0.75);
        } else {
            self.arc(x, y, end, to, rise);
        }
    }
    // Draw a straight line whole, in dashes or as a wave.
    pub(super) fn rule(&mut self, x: f32, y: f32, dx: f32, dy: f32, weight: f32, stroke: Stroke) {
        let step = match stroke {
            Stroke::Solid => return self.line(x, y, dx, dy, weight),
            Stroke::Dashed => 2.34,
            Stroke::Wave => 0.9,
        };
        let count = (dx.hypot(dy) / step).round().max(1.);
        let (u, v) = (dx / count, dy / count);
        for k in 0..count as usize {
            let (x, y) = (x + u * k as f32, y + v * k as f32);
            if stroke == Stroke::Wave {
                let swing = if k % 2 == 0 { -0.5 } else { 0.5 };
                let handles = [(x + u / 3., y + swing), (x + u - u / 3., y + v + swing)];
                self.curve([(x, y), handles[0], handles[1], (x + u, y + v)], 4, 1.);
            } else {
                self.line(x, y, u * 0.6, v * 0.6, weight);
            }
        }
    }
    // Draw a cubic curve in short lines, each covering part of its step.
    pub(super) fn curve(&mut self, [a, b, c, d]: [(f32, f32); 4], count: usize, ink: f32) {
        let at = |t: f32| {
            let s = 1. - t;
            let mix = |a, b, c, d| {
                s * s * s * a + 3. * s * s * t * b + 3. * s * t * t * c + t * t * t * d
            };
            (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
        };
        for k in 0..count {
            let (x, y) = at(k as f32 / count as f32);
            let (u, v) = at((k as f32 + ink) / count as f32);
            self.line(x, y, u - x, v - y, 0.17);
        }
    }
    fn dots(&mut self, x: f32, y: f32, count: usize) {
        for k in 0..count {
            let x = x + spacing::FIRST_DOT + k as f32 * spacing::DOT_STEP;
            self.put(x, y, Shape::Dot);
        }
    }
    // Set a pair of brackets around ink between two edges.
    fn enclose(&mut self, left: f32, right: f32, y: f32, code: u16, scale: f32) {
        let gap = spacing::ENCLOSURE_GAP * scale;
        self.glyph(left - gap - font::glyph(code).0 * scale, y, code, scale, "");
        self.glyph(right + gap, y, code + 1, scale, "");
    }
    // Draw the notes of a small staff closer to their beat.
    fn shrink(&mut self, from: usize, x: f32, size: f32) {
        for item in &mut self.items[from..] {
            if (item.x - x).abs() < 4. && !matches!(item.shape, Shape::Arc { .. }) {
                item.x = x + (item.x - x) * size;
            }
        }
    }
    // Spread the systems of a full page. Each entry of `starts` is a system's first item.
    fn justify(&mut self, starts: &[usize], footer: f32) {
        let last = starts.len() - 1;
        let room = self.height - self.systems[last].1 - 1. - footer;
        let gap = (room / last.max(1) as f32).clamp(0., 9.06);
        for (k, &from) in starts.iter().enumerate().skip(1) {
            self.items[from..].iter_mut().for_each(|i| i.y += gap);
            self.systems[k].0 += gap * k as f32;
            self.systems[k].1 += gap * k as f32;
        }
        for b in &mut self.bars {
            b.y += gap * b.system as f32;
        }
    }
    fn append(&mut self, other: Page, dy: f32, size: f32) {
        let offset = self.items.len();
        for (start, end, key, strings) in other.groups {
            self.groups
                .push((offset + start, offset + end, key, strings));
        }
        for Item { x, y, mut shape } in other.items {
            match &mut shape {
                Shape::Glyph { scale: a, .. } | Shape::Text { size: a, .. } => *a *= size,
                Shape::Line {
                    dy: a, weight: b, ..
                }
                | Shape::Arc { rise: a, dy: b, .. } => {
                    *a *= size;
                    *b *= size;
                }
                _ => (),
            }
            self.put(x, y * size + dy, shape);
        }
    }
    fn header(&mut self, score: &Score) -> f32 {
        let (mut y, mut below) = (1., 0.); // how far the last line hangs below y
        // Some files store a bare name and others a whole credit line.
        let words = match score.lyricist.as_str() {
            s if s.is_empty() || s.contains([':', '\n']) || s.contains(" by ") => s.to_owned(),
            s => format!("Words: {s}"),
        };
        for (s, size) in [
            (&score.title, 3_f32),
            (&score.subtitle, 2.06),
            (&score.composer, 1.83),
            (&words, 1.83),
            (&score.tuning, 1.45),
        ] {
            let size = self.pick(size, size.max(1.79));
            for line in spacing::wrap(s, size, self.width - 6.) {
                y += (size * 1.19 + 0.53).max(below + size);
                below = size * 0.3;
                let size = size.min((self.width - 6.) / text_width(&line, 1.));
                self.label(self.width / 2., y, &line, size);
            }
        }
        if y > 1. {
            self.header = Some((1., y + 0.7));
        }
        if score.figure_height > 0. {
            y += 1.;
            self.figure = Some((y, y + score.figure_height));
            y += score.figure_height;
        }
        if score.frames.is_empty() {
            return y + 0.97;
        }
        y += 0.3;
        let mut x = 3.;
        for (name, frets) in &score.frames {
            let w = (frets.len() as f32 + 1.).max(text_width(name, 1.5) + 1.);
            if x + w > self.width - 2. {
                x = 3.;
                y += 11.;
            }
            let left = x + (w - frets.len() as f32 + 1.) / 2.;
            self.label(x + w / 2., y + 2.1, name, 1.5);
            let first = frets.iter().copied().filter(|&f| f > 0).min();
            let high = frets.iter().any(|&f| f > 5);
            let start = if high { first.unwrap_or(1) } else { 1 };
            if start > 1 {
                self.label(left - 1., y + 5., &start.to_string(), 1.);
            }
            for k in 0..=5 {
                let weight = if k == 0 && start == 1 { 0.25 } else { 0.09 };
                self.line(left, y + 4. + k as f32, frets.len() as f32 - 1., 0., weight);
            }
            for (j, &f) in frets.iter().enumerate() {
                let at = left + j as f32;
                self.line(at, y + 4., 0., 5., 0.09);
                if f <= 0 {
                    self.label(at, y + 3.65, if f == 0 { "o" } else { "×" }, 1.1);
                } else if f - start < 5 {
                    self.put(at, y + 4.5 + (f - start) as f32, Shape::Dot);
                }
            }
            x += w;
        }
        y + 11.
    }
    // Set the copyright line at the foot of the page.
    fn footer(&mut self, rights: &str) {
        let size = self.pick(1.64, 1.85);
        let lines = spacing::wrap(rights, size, self.width - 6.);
        let end = self.systems.last().map_or(0., |s| s.1);
        let room = lines.len() as f32 * size * 1.4 + 1.;
        self.height = self.height.max(end + 1. + room);
        for (line, i) in lines.iter().rev().zip(0..) {
            let y = self.height - 1. - i as f32 * size * 1.4;
            let size = size.min((self.width - 6.) / text_width(line, 1.));
            self.label(self.width / 2., y, line, size);
        }
    }
    // Draw brackets, braces and shared barlines, each group outside those it overlaps.
    fn groups(&mut self, score: &Score, row: &[Measure], bases: &[f32], left: f32) {
        let first = row[0].bar;
        for (g, x) in score.groups.iter().zip(score.group_offsets(first)) {
            let (a, z) = (*g.staves.start(), *g.staves.end());
            let (top, bottom) = (bases[a], bases[z] + first.staves[z].depth());
            let height = bottom - top;
            let x = left - x;
            match g.symbol.as_str() {
                "bracket" => {
                    self.line(x, top - 0.32, 0., height + 0.64, 0.51);
                    self.glyph(x - 0.22, top - 0.32, 0xe003, 1., "");
                    self.glyph(x - 0.22, bottom + 0.32, 0xe004, 1., "");
                }
                "brace" => self.glyph(x - 0.42, bottom, 0xe000, height / 4., ""),
                "square" | "line" => {
                    self.line(x, top, 0., height, 0.147);
                    for y in [top, bottom].into_iter().filter(|_| g.symbol == "square") {
                        self.line(x, y, left - x, 0., 0.147);
                    }
                }
                _ => (),
            }
            for j in (a..z).filter(|_| g.barline) {
                let top = bases[j] + first.staves[j].depth();
                self.join(row, top, bases[j + 1] - top);
            }
        }
    }
    // Continue barlines through the gap between two staves.
    fn join(&mut self, row: &[Measure], top: f32, height: f32) {
        for m in row {
            if m.bar.repeat {
                self.barline(m.left + m.bar.repeat_x(), top, "start", height, false);
            }
            if !matches!(m.bar.end.as_str(), "tick" | "short") {
                self.barline(m.right, top, &m.bar.end, height, false);
            }
        }
    }
    fn barline(&mut self, x: f32, y: f32, style: &str, height: f32, dots: bool) {
        let dir = if style == "start" { 1. } else { -1. };
        if dots && matches!(style, "start" | "repeat") {
            for d in [height / 2. - 0.5, height / 2. + 0.5] {
                self.put(x + dir * 1.58, y + d, Shape::Dot);
            }
        }
        // Each stroke's distance inside the bar, and its weight.
        let (light, heavy) = (0.147, 0.51);
        let strokes: &[_] = match style {
            "none" => &[],
            "start" | "repeat" | "light-heavy" => &[(0., heavy), (0.65, light)],
            "light-light" => &[(0., light), (0.65, light)],
            "heavy" => &[(0., heavy)],
            "heavy-light" => &[(0., light), (0.65, heavy)],
            "heavy-heavy" => &[(0., heavy), (0.73, heavy)],
            _ => &[(0., light)],
        };
        for &(dx, weight) in strokes {
            let x = x + dir * dx;
            match style {
                "dashed" => self.rule(x, y, 0., height, weight, Stroke::Dashed),
                "dotted" => {
                    for k in 0..height.round() as usize {
                        self.put(x, y + k as f32 + 0.5, Shape::Dot);
                    }
                }
                "tick" => self.line(x, y - 0.5, 0., 1., weight),
                "short" => self.line(x, y + height / 4., 0., height / 2., weight),
                _ => self.line(x, y, 0., height, weight),
            }
        }
    }
    fn staff(&mut self, s: Staff, left: f32, right: f32) {
        if s.chart() {
            self.barline(left, 0., "", 4., true);
            return;
        }
        if s.mode == NotationMode::Jianpu {
            let i = s.tonic();
            let label = format!("1={}", views::pitch_name(i, s.alter(i)));
            self.caption(left + 3., 2.6, &label, 1.8, "tonic");
            return;
        }
        if s.strings == 0 {
            for l in 0..s.lines {
                self.line(left, l as f32, right - left, 0., font::STAFFLINE);
            }
        }
        s.prefix(|x, y, code| self.glyph(left + x, y, code, 1., ""));
    }
}

#[derive(Default)]
pub(super) struct Carry {
    pub(super) frets: BTreeMap<(u32, i16), (f32, i16)>,
    glissandi: BTreeMap<u32, (f32, f32, Stroke)>,
    dashed: BTreeSet<u32>,
    arcs: BTreeMap<u32, (f32, f32, f32)>,
    notes: usize,                      // the first item that belongs to a note
    cross: Vec<(u32, bool, f32, f32)>, // ends of curves between staves
    tremolos: BTreeMap<u32, (f32, f32)>,
    beams: BTreeMap<u32, (f32, f32, f32, f32)>, // inner edge: x, y, slope and side of the notes
    lines: Lines,
    // The items of a sign outside the slurs, if it is below, and if it stands on another.
    signs: Vec<(Range<usize>, bool, bool)>,
    extenders: Vec<Extender>,
    ending: bool,
    started: bool,
}
impl Carry {
    pub(super) fn open(&mut self, (id, cross): Link, x: f32, y: f32, rise: f32) {
        if cross {
            self.cross.push((id, true, x, y));
        } else {
            self.arcs.insert(id, (x, y, rise));
        }
    }
    // Return the start of a curve on this staff.
    pub(super) fn close(&mut self, (id, cross): Link, x: f32, y: f32) -> Option<(f32, f32, f32)> {
        if cross {
            self.cross.push((id, false, x, y));
        }
        self.arcs.remove(&id)
    }
}
// A line under the notes that hold a syllable, or the hyphens before the next one.
#[derive(Clone)]
struct Extender {
    hyphen: bool,
    voice: u32,
    verse: usize,
    from: f32,
    to: f32,
    open: bool,
}

// Curves between staves arch upward.
const CROSS_RISE: f32 = -1.41;
const ORNAMENT_ACCIDENTAL: f32 = 0.66;

struct Measure<'a> {
    bar: &'a Bar,
    left: f32,
    right: f32,
    columns: &'a spacing::Spacing,
    tension: f32,
}
impl Measure<'_> {
    fn x(&self, n: &Note) -> f32 {
        self.at(n.time) + n.dx
    }
    // Place a time between two columns in proportion.
    fn at(&self, t: u32) -> f32 {
        let place = |(&t, col): (&u32, &spacing::Column)| {
            (t, self.left + col.note + col.spring * self.tension)
        };
        let end = (self.bar.duration, self.right);
        let next = self.columns.x.range(t..).next().map_or(end, place);
        match self.columns.x.range(..t).next_back().map(place) {
            Some((from, x)) if from < t && t < next.0 => {
                x + (next.1 - x) * (t - from) as f32 / (next.0 - from) as f32
            }
            _ => next.1,
        }
    }
}
impl Score {
    // Distance from the staves to each bracket or brace.
    fn group_offsets(&self, first: &Bar) -> Vec<f32> {
        let mut offsets: Vec<f32> = vec![];
        for (i, g) in self.groups.iter().enumerate() {
            let brace = g.staves.clone().any(|j| first.staves[j].grand);
            let within = self.groups[..i].iter().zip(&offsets).filter(|(a, _)| {
                a.symbol != "none"
                    && !a.symbol.is_empty()
                    && a.staves.start() <= g.staves.end()
                    && g.staves.start() <= a.staves.end()
            });
            let edge = within
                .map(|(_, x)| *x)
                .fold(if brace { 1.6 } else { 0. }, f32::max);
            offsets.push(edge + 0.84);
        }
        offsets
    }

    /// Paginate in staff spaces. A system too large for its page expands the page.
    pub fn layout(&self, width: f32, height: f32) -> Vec<Page> {
        self.layout_with(width, height, &LayoutOptions::default())
    }

    /// Lay out one cropped, untitled image with at most `bars_per_line` bars per line.
    pub fn excerpt(&self, width: f32, bars_per_line: usize) -> Page {
        self.excerpt_with(width, bars_per_line, &LayoutOptions::default())
    }

    /// Keep the first `bars` printed bars, but at least one.
    pub fn truncate(&mut self, bars: usize) {
        self.bars.truncate(bars.max(1));
    }

    pub(super) fn pages(
        &self,
        width: f32,
        height: f32,
        fixed: Option<usize>,
        options: &LayoutOptions,
    ) -> Vec<Page> {
        let large_print = options.large_print;
        let scale = if large_print { 1.5 } else { 1. };
        // The second bound replaces NaN.
        let width = (width / scale).clamp(32., 4096.).max(32.);
        let height = (height / scale).max(24.);
        let blank = || Page {
            large_print,
            width,
            height,
            ..Default::default()
        };
        let mut p = blank();
        let mut pages = vec![];
        let mut y = if fixed.is_none() { p.header(self) } else { 0.6 };
        let mut carry = Vec::from_iter(self.names.iter().map(|_| Carry::default()));
        let mut between = BTreeMap::new();
        let measure = |tight| -> Vec<_> {
            let bars = self.bars[..1].iter().chain(&self.bars).zip(&self.bars);
            bars.map(|(last, b)| b.spacing(last, large_print, tight))
                .collect()
        };
        let (loose, tight) = (measure(false), measure(true));
        let label_size = 2.17;
        let ensemble = self.bars[0].ids.len() > 1;
        let offsets = self.group_offsets(&self.bars[0]);
        let margin = 3. + (offsets.into_iter().fold(0., f32::max) - 1.).max(0.);
        let room = |names: &[String]| {
            names
                .iter()
                .filter(|s| ensemble && !s.is_empty())
                .map(|s| text_width(s, label_size) + 1.)
                .fold(0., f32::max)
                .min(width * 0.3)
        };
        let indent = room(&self.names);
        let later = room(&self.short);
        let next = match fixed {
            Some(limit) => {
                // Only scan from actual line starts, even when the whole score fits on one line.
                let mut next = vec![0; self.bars.len()];
                let mut start = 0;
                for run in self.bars.chunk_by(Bar::joins) {
                    for line in run.chunks(limit) {
                        next[start] = start + line.len();
                        start += line.len();
                    }
                }
                next
            }
            None => {
                let room = width - 3. - margin - later;
                let indent = indent - later;
                spacing::breaks(&self.bars, &loose, &tight, room, indent, options.breaks)
            }
        };
        let mut start = 0;
        let mut starts = vec![];
        while start < self.bars.len() {
            let end = next[start];
            let first = &self.bars[start];
            let left = margin + if start == 0 { indent } else { later };
            let x0 = left + first.prefix();
            let mut x = x0;
            let size = |line: &[spacing::Spacing]| {
                line.iter().map(|s| s.min + s.key).sum::<f32>() - line[0].key
            };
            let room = width - 3. - x;
            let mut spacing = &loose[start..end];
            if size(spacing) > room {
                spacing = &tight[start..end];
            }
            let spring: f32 = spacing.iter().map(|s| s.spring).sum();
            let mut tension = ((room - size(spacing)) / spring).max(0.);
            if fixed.is_none()
                && self.figure_height == 0.
                && end == self.bars.len()
                && tension > 4.42
            {
                tension = 1.1;
            }
            let mut row = blank();
            let mut measures = vec![];
            for (bar, columns) in self.bars[start..end].iter().zip(spacing) {
                x += if measures.is_empty() { 0. } else { columns.key };
                let right = x + columns.min + tension * columns.spring;
                measures.push(Measure {
                    bar,
                    left: x,
                    right,
                    columns,
                    tension,
                });
                x = right;
            }
            let mut previous: Option<Sky> = None;
            let mut base = 0.;
            let mut bases = vec![];
            for (j, state) in carry.iter_mut().enumerate() {
                let mut staff = blank();
                staff.staff(first.staves[j], left, x);
                if left > margin {
                    let names = if start == 0 { &self.names } else { &self.short };
                    let room = left - margin;
                    let lines = spacing::wrap(&names[j], label_size, room);
                    let first = 2.5 - lines.len().saturating_sub(1) as f32 * label_size * 0.7;
                    for (k, line) in lines.iter().enumerate() {
                        let size = label_size.min(room / text_width(line, 1.));
                        let y = first + k as f32 * label_size * 1.4;
                        staff.caption((room + 3.) / 2., y, line, size, "label");
                    }
                }
                let s = first.staves[j];
                let mut sky = staff.music(j, &measures, state);
                sky.scale(s.size);
                staff.groups.push((0, staff.items.len(), s.key, s.strings));
                if let Some(prev) = previous {
                    base += prev.gap(&sky);
                }
                previous = Some(sky);
                bases.push(base);
                row.append(staff, base, s.size);
            }
            let span = (base + first.staves.last().unwrap().depth()).max(1.);
            if bases.len() > 1 {
                row.line(left, 0., 0., span, 0.147);
            }
            for (j, pair) in bases.windows(2).enumerate() {
                if first.staves[j].grand {
                    let bottom = pair[1] + first.staves[j + 1].depth();
                    let top = pair[0] + first.staves[j].depth();
                    row.glyph(left - 1.67, bottom, 0xe000, (bottom - pair[0]) / 4., "");
                    row.join(&measures, top, pair[1] - top);
                }
            }
            row.groups(self, &measures, &bases, left);
            row.cross_beams(&measures, &bases);
            row.cross_curves(&mut carry, &bases, &mut between, x0 - 0.56, x);
            let (top, bottom) = row.items.iter().fold((0_f32, span), |(t, b), i| {
                let v = i.bounds();
                (t.min(v[1]), b.max(v[3]))
            });
            let depth = bottom - top;
            let first_page = pages.is_empty() && !self.rights.is_empty();
            let footer = if first_page { 3. } else { 0. };
            let full = y + depth + 1. + footer > height || options.breaks && first.new_page;
            if full && fixed.is_none() && !p.systems.is_empty() {
                p.justify(&starts, footer);
                starts.clear();
                pages.push(p);
                p = blank();
                y = 0.065;
            }
            p.staves = first.staves.len();
            for (k, m) in measures.iter().enumerate() {
                let edge = if k == 0 { left } else { m.left };
                p.bars.push(Anchor {
                    ids: m.bar.ids.clone(),
                    count: m.bar.rests.max(1),
                    system: p.systems.len(),
                    x: edge,
                    y: y - top,
                    width: m.right - edge,
                    height: span,
                });
            }
            p.width = p.width.max(x + 3.);
            p.height = p.height.max(y + depth + 1.);
            p.systems.push((y, y + depth));
            starts.push(p.items.len());
            p.append(row, y - top, 1.);
            let gap = match (fixed, ensemble) {
                (Some(_), _) => 2.,
                (_, true) => 3.54,
                _ => 1.9,
            };
            y += depth + gap;
            start = end;
        }
        pages.push(p);
        if fixed.is_none() && !self.rights.is_empty() {
            pages[0].footer(&self.rights);
        }
        pages
    }
}

impl Meter {
    pub(super) fn place(&self, mut draw: impl FnMut(f32, f32, u16)) -> f32 {
        let groups = match self {
            Self::Symbol(code) => {
                draw(0., 0., *code);
                return font::glyph(*code).0;
            }
            Self::Numbers(groups) => groups,
        };
        let mut x = 0.;
        let advance = font::glyph(0xe080).0;
        for (beats, unit) in groups {
            if x > 0. {
                draw(x, 0., 0xe08c);
                x += advance;
            }
            let width = advance * beats.len().max(unit.len()) as f32;
            for (digits, y) in [(beats, -1.), (unit, 1.)] {
                let mut left = x + (width - advance * digits.len() as f32) / 2.;
                for digit in digits.bytes() {
                    let code = match digit {
                        b'+' => 0xe08c,
                        _ => 0xe080 + u16::from(digit - b'0'),
                    };
                    draw(left, y, code);
                    left += advance;
                }
            }
            x += width;
        }
        x
    }
}

impl Page {
    fn music(&mut self, j: usize, row: &[Measure], carry: &mut Carry) -> Sky {
        let left = row[0].left;
        let right = row.last().unwrap().right;
        let s = row[0].bar.staves[j];
        let mut directions = vec![];
        let mut lyrics = vec![];
        let mut endings = vec![];
        let mut tuplets = vec![];
        for (from, ..) in carry.glissandi.values_mut() {
            *from = left;
        }
        for e in &mut carry.extenders {
            (e.from, e.to) = (left, left);
        }
        let size = self.pick(1.5, 1.79);
        let half = |l: &Lyric| text_width(&l.text, size) / 2.;
        let frets = carry.frets.values_mut().map(|v| &mut v.0);
        for from in frets.chain(carry.arcs.values_mut().map(|v| &mut v.0)) {
            *from = left - 0.56;
        }
        for (i, m) in row.iter().enumerate() {
            let b = m.bar;
            for &(staff, time, change) in &b.clefs {
                if staff == j && !change.hide_clef && s.mode != NotationMode::Jianpu {
                    let col = &m.columns.x[&time];
                    let x = m.left + col.clef + col.spring * m.tension;
                    self.glyph(x, change.clef_y(), change.clef, 0.8, "");
                }
            }
            if i > 0 {
                row[i - 1].bar.staves[j].new_key(b.staves[j], |x, y, code| {
                    self.glyph(m.left - m.columns.key + x, y, code, 1., "");
                });
            }
            for (_, meter) in b.meters.iter().filter(|(staff, _)| *staff == j) {
                meter.place(|x, y, code| {
                    self.glyph(m.left + 0.52 + x, s.height() / 2. + y, code, 1., "")
                });
            }
            // One line has a barline taller than itself.
            let (y, height) = match s.height() {
                0. => (-1., 2.),
                height => (0., height),
            };
            if b.repeat {
                self.barline(m.left + b.repeat_x(), y, "start", height, true);
            }
            self.barline(m.right, y, &b.end, height, true);
            let sign = match b.styles[j].0 {
                1 => Some((0xe500, (m.left + m.right) / 2.)),
                2 => Some((0xe501, m.right)),
                _ => None,
            };
            if let Some((code, x)) = sign {
                let width = font::glyph(code).0;
                let x = (x - width / 2.).min(right - width - 0.5);
                self.glyph(x, s.height() / 2., code, 1., "");
            }
            if b.rests > 1 {
                let x = m.left + b.meter_width() + 0.65;
                let w = m.right - x - 0.65;
                self.line(x, s.height() / 2., w, 0., 0.95);
                for e in [x, x + w] {
                    self.line(e, s.height() / 2. - 1., 0., 2., 0.14);
                }
                self.label(x + w / 2., -0.67, &b.rests.to_string(), 1.59);
            }
            if j == 0 && (carry.ending || !b.ending.is_empty()) {
                endings.push(m);
                carry.ending = !b.stop_ending;
            }
            for mark in &b.marks {
                if mark.staff == j {
                    if s.chart() && matches!(mark.kind.as_str(), "harmony" | "implied") {
                        self.caption(m.at(mark.time), 2.75, &mark.text, 2.33, "harm");
                    } else {
                        directions.push((m.at(mark.time) + mark.dx, mark));
                    }
                }
            }
        }
        // Draw in time order so that every curve opens before it closes.
        let mut visits = vec![];
        groups(row, |group, i| {
            if group[i].1.staff == j {
                visits.push((group.to_vec(), i));
            }
        });
        visits.sort_by(|(a, i), (b, k)| {
            let key = |(m, n): Beamed| (n.time, !n.grace, m.left);
            let (a, b) = (key(a[*i]), key(b[*k]));
            a.2.total_cmp(&b.2).then((a.0, a.1).cmp(&(b.0, b.1)))
        });
        carry.notes = self.items.len();
        carry.signs.clear();
        for (group, i) in &visits {
            let ((m, n), i) = (group[*i], *i);
            let x = m.x(n);
            let from = self.items.len();
            if s.mode == NotationMode::Jianpu {
                self.digits(n, x, s, carry);
            } else if s.strings > 0 {
                self.tab_note(n, x, s, group.len() > 1, carry);
                if !s.paired {
                    for (level, dx) in beams(group, i, |(m, a)| m.x(a)) {
                        self.line(x, s.height() + 3.2 - level * 0.72, dx, 0., 0.46);
                    }
                }
            } else {
                self.note(i, x, group, carry);
            }
            self.shrink(from, x, s.size);
            if let Some(t) = n.tuplet.as_ref().filter(|_| !s.paired) {
                let last = group[group.len() - 1];
                let whole = i == 0 && group.len() > 1 && t.end.is_none_or(|t| t == last.1.time);
                let end = t.end.map_or(last.0.x(last.1), |t| m.at(t));
                let below = match (s.mode, s.strings) {
                    (NotationMode::Jianpu, _) => false,
                    (_, 1..) => true,
                    _ => t.below.unwrap_or(!direction(group, s.height())),
                };
                tuplets.push((x, end, below, &t.text, t.bracket.unwrap_or(!whole)));
            }
            for e in &mut carry.extenders {
                let lyric = n.lyrics.iter().find(|l| l.verse == e.verse);
                let sung = lyric.is_some_and(|l| !l.text.is_empty());
                if e.hyphen {
                    if e.open
                        && let Some(l) = lyric.filter(|_| sung)
                    {
                        e.to = x - half(l);
                        e.open = false;
                    }
                } else if e.voice == n.voice {
                    if e.open && !sung && !n.heads.is_empty() {
                        e.to = x + 0.6;
                    }
                    let stop = lyric.is_some_and(|l| l.extend == Some(false));
                    e.open &= !(sung || stop || n.heads.is_empty());
                }
            }
            for l in &n.lyrics {
                if l.hyphen || l.extend == Some(true) && !l.text.is_empty() {
                    let from = x + half(l) + if l.hyphen { 0. } else { 0.32 };
                    carry.extenders.push(Extender {
                        hyphen: l.hyphen,
                        voice: n.voice,
                        verse: l.verse,
                        from,
                        to: from,
                        open: true,
                    });
                }
                lyrics.push((x, l));
            }
        }
        if s.strings > 0 {
            self.strings(s, left - row[0].bar.prefix(), right);
        }
        for &(x, h, stroke) in carry.glissandi.values() {
            self.rule(x, h, right - x, 0., 0.14, stroke);
        }
        for (id, &(x, h, rise)) in &carry.arcs {
            let dashed = carry.dashed.contains(id);
            self.slur(carry.notes, [x, h, right, h], rise, dashed);
        }
        let mut sky = self.music_skyline(left, right, carry);
        for (a, b, below, text, bracket) in tuplets {
            let (a, b) = (a - 0.31, b + 0.31);
            let dir = if below { 1. } else { -1. };
            let y = sky.edge(a, b, below) + dir * 1.42;
            let from = self.items.len();
            let (middle, size) = ((a + b) / 2., 2.06);
            let gap = if text.is_empty() { 0. } else { 0.54 };
            let half = text_width(text, size) / 2. + gap;
            if bracket {
                for (x, end) in [(a, middle - half), (b, middle + half)] {
                    self.line(x, y, end - x, 0., 0.12);
                    self.line(x, y, 0., -dir * 0.75, 0.12);
                }
            }
            self.label(middle, y + 0.5, text, size);
            sky.include(&self.items[from..]);
        }
        let baseline = sky.edge(left, right, true) + 1.44;
        let from = self.items.len();
        let step = if lyrics.iter().any(|(_, l)| l.dots != 0) {
            3.2
        } else {
            self.pick(1.94, 2.32)
        };
        for (x, l) in lyrics {
            let y = baseline + l.verse as f32 * step;
            self.caption(x, y, &l.text, 1.5, "verse");
            for i in 0..l.dots.unsigned_abs() {
                let d = 0.35 * i as f32;
                let dy = if l.dots > 0 { -1.55 - d } else { 0.5 + d };
                self.put(x, y + dy, Shape::Dot);
            }
        }
        for e in &carry.extenders {
            let y = baseline + e.verse as f32 * step;
            let gap = e.to - e.from;
            if !e.hyphen {
                if gap > 0.5 {
                    self.line(e.from, y, gap, 0., 0.13);
                }
            } else if e.open && e.from > left {
                self.line(e.from + 0.15, y - 0.45, 0.32, 0., 0.19);
            } else if gap > 0.5 {
                let count = (gap / 12.36).ceil();
                for k in 0..count as usize {
                    let x = e.from + gap * (k as f32 + 0.5) / count;
                    self.line(x - 0.16, y - 0.45, 0.32, 0., 0.19);
                }
            }
        }
        carry.extenders.retain(|e| e.open);
        sky.include(&self.items[from..]);
        self.directions(&mut sky, directions, &mut carry.lines, left, right);
        let y = sky.edge(left, right, false) - 1.98;
        let from = self.items.len();
        for m in endings {
            self.line(m.left, y, m.right - m.left, 0., 0.13);
            if !m.bar.ending.is_empty() {
                self.line(m.left, y, 0., 1.56, 0.13);
                self.label(m.left + 1., y + 1.56, &m.bar.ending, 1.37);
            }
        }
        sky.include(&self.items[from..]);
        self.stack_labels(&mut sky);
        // Number the first bar of every system but the first.
        if j == 0 && carry.started {
            let from = self.items.len();
            let (number, size) = (&row[0].bar.number, 2.04);
            let x = left - row[0].bar.prefix();
            let width = text_width(number, size);
            let y = sky.edge(x, x + width, false) - 1.01;
            self.label(x + width / 2., y, number, size);
            sky.include(&self.items[from..]);
        }
        carry.started = true;
        sky
    }

    // Set ornaments and fermatas outside the notes and slurs.
    fn music_skyline(&mut self, left: f32, right: f32, carry: &Carry) -> Sky {
        let mut sky = Sky::new(left, right);
        let mut from = 0;
        for (sign, ..) in &carry.signs {
            sky.include(&self.items[from..sign.start]);
            from = sign.end;
        }
        sky.include(&self.items[from..]);
        // Measure every sign against the notes first so neighbors stay level.
        let mut last = 0.;
        for &(ref sign, below, stacked) in &carry.signs {
            let items = &mut self.items[sign.clone()];
            let extreme = |side: usize, pick: fn(f32, f32) -> f32| {
                items.iter().map(|i| i.bounds()[side]).reduce(pick).unwrap()
            };
            let (top, bottom) = (extreme(1, f32::min), extreme(3, f32::max));
            let edge = sky.edge(extreme(0, f32::min), extreme(2, f32::max), below);
            let shift = if below {
                (edge + 0.28 - top).max(0.)
            } else {
                let edge = if stacked { edge.min(last) } else { edge };
                (edge - 0.31 - bottom).min(0.)
            };
            last = if below { last } else { top + shift };
            items.iter_mut().for_each(|i| i.y += shift);
        }
        for (sign, ..) in &carry.signs {
            sky.include(&self.items[sign.clone()]);
        }
        sky
    }

    // Keep syllables and tuplet numbers on their beats when voices overlap.
    fn stack_labels(&mut self, sky: &mut Sky) {
        let mut labels = Vec::<[f32; 4]>::new();
        for item in &mut self.items {
            if !matches!(item.shape, Shape::Text { .. }) {
                continue;
            }
            let below = item.y > 2.;
            let mut rect = item.bounds();
            while let Some(&[_, top, _, bottom]) = labels
                .iter()
                .find(|&&[l, t, r, b]| rect[0] < r && rect[2] > l && rect[1] < b && rect[3] > t)
            {
                item.y += if below {
                    bottom - rect[1] + 0.48
                } else {
                    top - rect[3] - 0.48
                };
                rect = item.bounds();
            }
            labels.push(rect);
            sky.include(std::slice::from_ref(item));
        }
    }
}

type Beamed<'a> = (&'a Measure<'a>, &'a Note);

// Visit notes in score order with their beam groups. Grace notes have their own.
// A beam can pass over rests, across barlines and into another voice.
fn groups<'a>(row: &'a [Measure<'a>], mut visit: impl FnMut(&[Beamed<'a>], usize)) {
    let bar = |m: &'a Measure<'a>| m.bar.notes.iter().map(move |n| (m, n));
    let notes: Vec<Beamed> = row.iter().flat_map(bar).collect();
    let mut runs: Vec<(Vec<Beamed>, usize)> = vec![];
    let beamed = |a: &Note| !a.stemless && !a.heads.is_empty();
    for (i, &(m, n)) in notes.iter().enumerate() {
        let next =
            |r: &&mut (Vec<Beamed>, usize)| r.0.get(r.1).is_some_and(|a| std::ptr::eq(a.1, n));
        if let Some((run, index)) = runs.iter_mut().find(next) {
            visit(run, *index);
            *index += 1;
            continue;
        }
        let mut run = vec![(m, n)];
        if beamed(n) && matches!(n.beams[0], Beam::Begin | Beam::Continue) {
            let heads = |a: &&Beamed| a.1.grace == n.grace && !a.1.heads.is_empty();
            // Look in this voice first, then in every voice of the bar.
            for own in [true, false] {
                run.truncate(1);
                for &a in notes[i + 1..].iter().filter(heads) {
                    let last = run[run.len() - 1];
                    let ordered = !std::ptr::eq(a.0, last.0) || a.1.time >= last.1.time;
                    match a.1.beams[0] {
                        _ if own && a.1.voice != n.voice => continue,
                        _ if !own && !std::ptr::eq(a.0, m) => break,
                        Beam::Continue | Beam::End if beamed(a.1) && ordered => run.push(a),
                        Beam::None if a.1.voice != n.voice => continue,
                        _ => break,
                    }
                    if a.1.beams[0] == Beam::End {
                        break;
                    }
                }
                if run[run.len() - 1].1.beams[0] == Beam::End {
                    break;
                }
            }
        }
        visit(&run, 0);
        runs.retain(|r| r.1 < r.0.len());
        runs.push((run, 1));
    }
}

// The highest and lowest heads.
fn reach(group: &[Beamed], height: f32) -> (f32, f32) {
    let heads = || group.iter().flat_map(|v| &v.1.heads).map(|h| h.y);
    (heads().fold(height, f32::min), heads().fold(0., f32::max))
}

// Beamed notes share the direction of the first.
fn direction(group: &[Beamed], height: f32) -> bool {
    let (high, low) = reach(group, height);
    let first = group[0].1;
    first.stem.unwrap_or(first.grace || high + low > height)
}

fn beams<'a>(
    group: &[Beamed<'a>],
    i: usize,
    x: impl Fn(Beamed<'a>) -> f32,
) -> impl Iterator<Item = (f32, f32)> {
    let n = group[i].1;
    let next = group.get(i + 1).copied();
    let levels = if group.len() > 1 { n.value - 2 } else { 0 };
    (0..levels.max(0) as usize).filter_map(move |level| {
        let implicit = |a: &Note| a.value > level as i8 + 2 && a.beams[level] == Beam::None;
        let dx = match (n.beams[level], next) {
            (Beam::Forward, _) => n.scale(),
            (Beam::Backward, _) => -n.scale(),
            (Beam::Begin | Beam::Continue, Some(end))
                if matches!(end.1.beams[level], Beam::Continue | Beam::End) =>
            {
                x(end) - x(group[i])
            }
            // Infer secondary beams only between notes that omit the level.
            (Beam::None, Some(end)) if implicit(end.1) => x(end) - x(group[i]),
            (Beam::None, _) if i == 0 => n.scale(),
            (Beam::None, _) if !implicit(group[i - 1].1) => -n.scale(),
            _ => return None,
        };
        Some((level as f32, dx))
    })
}

impl Page {
    // Return the center of the rest.
    fn rest(&mut self, n: &Note, x: f32, m: &Measure, up: bool, carry: &Carry) -> f32 {
        let dir = if up { -1. } else { 1. };
        let height = m.bar.staves[n.staff].height();
        let center = height / 2.;
        let whole = if n.value == 0 { center.min(1.) } else { 0. };
        let shift = if n.polyphonic { dir * 2.02 } else { 0. };
        let mut y = n.rest_y.unwrap_or(center - whole + shift);
        // Center a rest that has the staff to itself.
        let alone = |a: &Note| a.staff != n.staff || a.time == n.time && a.heads.is_empty();
        let mut cx = if n.value == 0 && !n.polyphonic && m.bar.notes.iter().all(alone) {
            (m.left + m.bar.meter_width() + m.right) / 2.
        } else {
            x
        };
        let (width, _, bounds) = font::glyph(n.rest());
        let half = width * n.scale() / 2.;
        // Clear the noteheads above or below, and simultaneous stems on the same side.
        if n.polyphonic {
            let (above, below) = (1. - bounds[1], 1. + bounds[3]);
            let near = |a: &&Note| a.staff == n.staff && (m.x(a) - cx).abs() < half + 1.;
            let notes: Vec<_> = m.bar.notes.iter().filter(near).collect();
            let mut heads: Vec<_> = notes.iter().flat_map(|a| &a.heads).map(|h| h.y).collect();
            heads.sort_by(|a, b| (a * dir).total_cmp(&(b * dir)));
            for head in heads {
                if y - head < above && head - y < below {
                    y = if up { head - below } else { head + above };
                }
            }
            let stem = |a: &&Note| a.stem == Some(up) && a.value > 0 && a.time == n.time;
            let reaches = |h: &Head| (y - h.y) * dir < 5.;
            let mut stems = notes.into_iter().filter(stem);
            if stems.any(|a| a.heads.iter().any(reaches)) {
                cx = x + dir * 0.62;
            }
        }
        // Move off a beam in whole spaces so that the hooks stay between the lines.
        if let Some(&(from, edge, slope, side)) = carry.beams.get(&n.voice) {
            let edge = edge + slope * (cx - from);
            let near = y + bounds[if side > 0. { 1 } else { 3 }] * n.scale();
            y += side * (0.25 - (near - edge) * side).max(0.).ceil();
        }
        self.glyph(cx - half, y, n.rest(), n.scale(), &n.id);
        self.dots(cx + half, y - 0.5, n.dots);
        cx
    }

    fn note(&mut self, i: usize, mut x: f32, group: &[Beamed], carry: &mut Carry) {
        let (m, n) = group[i];
        let staff = m.bar.staves[n.staff];
        let height = staff.height();
        let (high, low) = reach(group, height);
        let up = direction(group, height);
        let dir = if up { -1. } else { 1. };
        let scale = n.scale();
        if n.heads.is_empty() {
            x = self.rest(n, x, m, up, carry);
        }
        let code = spacing::head(n.value);
        let width = font::glyph(code).0 * scale;
        let end = n.heads.iter().map(|h| h.dx).fold(0., f32::max);
        for h in &n.heads {
            let cx = x + h.dx;
            let symbol = h.shape(code);
            let half = font::glyph(symbol).0 * scale / 2.;
            let ledger = half + spacing::LEDGER_EXTENSION * scale;
            let edge = h.y.clamp(0., height);
            let way = (h.y - edge).signum();
            for l in 1..=(h.y - edge).abs() as i32 {
                let y = edge + way * l as f32;
                self.line(cx - ledger, y, 2. * ledger, 0., font::LEGERLINE);
            }
            if let Some(g) = h.accidental {
                let x = x + h.accidental_x;
                self.glyph(x, h.y, g, scale, "");
                if let Some(code) = h.enclosure {
                    let [l, _, r, _] = font::glyph(g).2.map(|v| v * scale);
                    self.enclose(x + l, x + r, h.y, code, scale);
                }
            }
            if h.symbol != Some(musicxml::NO_HEAD) {
                self.put(
                    cx - half,
                    h.y,
                    Shape::Glyph {
                        code: symbol,
                        scale,
                        id: h.id.clone(),
                        color: h.color,
                    },
                );
            }
            if h.parentheses {
                self.enclose(cx - half, cx + half, h.y, 0xe26a, scale);
            }
            let raise = if h.y.fract() == 0. { 0.5 } else { 0. };
            self.dots(x + end + width / 2., h.y - raise, n.dots);
            if let Some(tie) = h.tie.1
                && let Some((from, y, r)) = carry.close(tie, cx - half, h.y - 0.39)
            {
                self.arc(from, y, cx - half, h.y + r * 0.5, r);
            }
            if h.tie.0.is_some() || h.let_ring {
                let side = h.tie_side.unwrap_or(if n.heads.len() > 1 {
                    if h.y < (high + low) / 2. { -1. } else { 1. }
                } else if n.polyphonic {
                    dir
                } else {
                    -dir
                });
                let y = h.y + side * 0.39;
                match h.tie.0 {
                    Some(tie) => carry.open(tie, cx + half, y, side * 0.56),
                    None => self.arc(cx + half, y, cx + half + 2., y, side * 0.56),
                }
            }
        }
        let heads = || n.heads.iter().map(|h| h.y);
        let top = heads().reduce(f32::min).unwrap_or(2.);
        let bottom = heads().reduce(f32::max).unwrap_or(2.);
        if let Some(arrow) = n.arpeggio {
            let at = x - n.left_extent() - spacing::ARPEGGIO;
            if arrow == Arpeggio::Bracket {
                self.line(at, top - 0.45, 0., bottom - top + 0.9, 0.14);
                for y in [top - 0.45, bottom + 0.45] {
                    self.line(at, y, 0.79, 0., 0.14);
                }
            } else {
                for k in 0..=(bottom - top).ceil() as usize {
                    self.glyph(at, top + k as f32, 0xe63c, 1., "");
                }
            }
            for dx in [-0.38, 0.38] {
                match arrow {
                    Arpeggio::Up => self.line(at + 0.25, top - 0.98, dx, 0.5, 0.14),
                    Arpeggio::Down => self.line(at + 0.25, bottom + 0.98, dx, -0.5, 0.14),
                    _ => (),
                }
            }
        }
        let cross = group.iter().any(|v| v.1.staff != n.staff);
        let mut over = high.min(0.) - 1.;
        let mut stem_tip = None;
        if staff.mode == NotationMode::Chant {
            return;
        }
        if n.has_stem() && !cross && !m.bar.styles[n.staff].1 {
            let sx = x + stem_x(up) * scale;
            let join = |h: &Head| h.y + font::stem_y(h.shape(code), up) * scale;
            let nearest = if up { f32::max } else { f32::min };
            let sy = n.heads.iter().map(join).reduce(nearest).unwrap();
            let pitch = |a: &Note| a.heads.first().map_or(2., |h| h.y);
            let a = group[0];
            let z = group[group.len() - 1];
            let start = a.0.x(a.1);
            let span = z.0.x(z.1) - start;
            let rise = ((pitch(z.1) - pitch(a.1)) * 0.49).clamp(-1.11, 1.11);
            let slope = (rise / span.max(1.)).clamp(-0.27, 0.27);
            let depth = group.iter().map(|a| a.1.value).max().unwrap();
            let grouped = group.len() > 1;
            let levels = if grouped { (depth - 4).max(0) } else { 0 };
            let length = (3.61 + levels as f32 * 0.88) * scale;
            let ends = group.iter().flat_map(|a| &a.1.heads).map(|h| h.y);
            let edge = ends.reduce(if up { f32::min } else { f32::max }).unwrap();
            let mut tip = edge + dir * length;
            // A stem reaches the middle line.
            if !n.grace {
                tip = dir * (dir * tip).max(dir * height / 2.);
            }
            tip += slope * (x - start - span / 2.);
            stem_tip = Some(tip);
            self.line(sx, sy, 0., tip - sy, font::STEM * scale);
            for k in (0..n.tremolo).filter(|_| n.tremolo_start.is_none()) {
                let y = (tip + if up { top } else { bottom }) / 2.
                    + (k as f32 - (n.tremolo - 1) as f32 / 2.) * 0.74;
                self.line(sx - 0.8, y + 0.27, 1.6, -0.54, 0.4);
            }
            over = over.min(tip - 1.);
            if !grouped && n.value >= 3 {
                let flag = n.flag(up);
                self.glyph(sx - font::STEM * scale / 2., tip, flag, scale, "");
                over = over.min(tip + font::glyph(flag).2[1] * scale - 0.35);
            }
            for (level, dx) in beams(group, i, |(m, a)| m.x(a)) {
                let y = tip - dir * (font::BEAM / 2. + level * 0.88) * scale;
                self.line(sx, y, dx, dx * slope, font::BEAM * scale);
            }
            if let Some((_, next)) = group.get(i + 1).filter(|_| !n.grace) {
                let more = (n.value.min(next.value) - 3).max(0) as f32;
                let edge = tip - dir * (font::BEAM + more * 0.88) * scale;
                carry.beams.insert(n.voice, (sx, edge, slope, -dir));
            } else if !n.grace {
                carry.beams.remove(&n.voice);
            }
            if n.grace_slash {
                self.line(sx - 0.71, tip - dir * 1.6, 1.54, -0.85, 0.156);
            }
        }
        // Set a two-note tremolo between the stems, or between heads without stems.
        if let Some(start) = n.tremolo_start {
            let side = if start { width / 2. } else { -width / 2. };
            let (x, y) = match stem_tip {
                Some(tip) => (x + stem_x(up) * scale, tip),
                None => (x + side, if up { high } else { low } + dir),
            };
            if start {
                carry.tremolos.insert(n.voice, (x, y));
            } else if let Some((from, h)) = carry.tremolos.remove(&n.voice) {
                let rise = (y - h).clamp(-0.9, 0.9);
                for k in 0..n.tremolo {
                    let y = (y + h - rise) / 2. - dir * (0.61 + k as f32 * 0.88);
                    self.line(from + 0.5, y, (x - from - 1.).max(0.5), rise, font::BEAM);
                }
            }
        }
        // Set articulations beside the heads and stems, inside any slur.
        let mut edges = [top - 0.5, bottom + 0.5];
        match stem_tip {
            Some(_) if up => edges[0] = edges[0].min(over + 1.),
            Some(tip) => edges[1] = edges[1].max(tip),
            None => (),
        }
        let mut signed = [false; 2];
        let articulation = |m: &&(u16, _)| matches!(m.0, 0xe4a0..=0xe4b7 | 0xed40);
        for &(code, side) in n.marks.iter().filter(articulation) {
            let (wide, _, bounds) = font::glyph(code);
            let [_, t, _, b] = bounds.map(|v| v * scale);
            let usual = match (code, n.polyphonic) {
                (0xe4ac, false) => -1.,
                (_, true) => dir,
                _ => -dir,
            };
            let side = side.unwrap_or(usual);
            let k = usize::from(side > 0.);
            let small = matches!(code, 0xe4a2 | 0xe4a4 | 0xe4a6);
            if !small {
                edges[k] = [edges[0].min(0.), edges[1].max(height)][k];
            }
            let mut y = edges[k] + side * (0.73 + (b - t) / 2.);
            // Inside the staff, stand in a space.
            if small && y > 0. && y < height {
                let space = y.floor() + 0.5;
                let near = (space - edges[k]) * side < (b - t) / 2. + 0.1;
                y = space + if near { side } else { 0. };
            }
            self.glyph(x - wide * scale / 2., y - (t + b) / 2., code, scale, "");
            edges[k] = y + side * (b - t) / 2.;
            signed[k] = true;
        }
        over = over.min(edges[0] - 0.5);
        let mut beside = x;
        for &(g, _) in n.marks.iter().filter(|m| !articulation(m)) {
            let wide = font::glyph(g).0;
            let from = self.items.len();
            match g {
                // An accidental follows its ornament.
                0xe260..=0xe283 | 0xe440..=0xe461 => {
                    self.glyph(beside + 0.24, over + 1.1, g, ORNAMENT_ACCIDENTAL, "");
                    carry.signs.last_mut().unwrap().0.end += 1;
                }
                // A pause follows its note, above any beam.
                0xe4ce | 0xe4d1 => {
                    let beam = stem_tip.filter(|_| up && group.len() > 1);
                    let y = beam.unwrap_or(0.).min(0.) - 0.4;
                    self.glyph(x + width / 2. + spacing::PAUSE_GAP, y, g, 1., "");
                }
                0xe4c1 | 0xe662 | 0xe665 => {
                    let tip = stem_tip.unwrap_or(height).max(edges[1]);
                    self.glyph(x - wide / 2., low.max(tip).max(height) + 1.1, g, 1., "");
                    carry.signs.push((from..from + 1, true, false));
                }
                // Slides into and out of a note stand beside its top head.
                0xe5d0 | 0xe5e0 => {
                    self.glyph(x - n.left_extent() - wide - 0.161, top, g, 1., "");
                }
                0xe5d5 | 0xe5d7 => {
                    let dots = spacing::dots(n.dots);
                    self.glyph(x + end + width / 2. + dots + 0.161, top, g, 1., "");
                }
                _ => {
                    self.glyph(x - wide / 2., over, g, 1., "");
                    carry.signs.push((from..from + 1, false, beside != x));
                    over -= 1.9;
                    beside = x + wide / 2.;
                }
            }
        }
        for span in &n.spans {
            if span.glissando {
                let key = span.link.0;
                if span.start {
                    let from = x + width / 2. + 0.172;
                    carry.glissandi.insert(key, (from, top, span.stroke));
                } else if let Some((a, y, stroke)) = carry.glissandi.remove(&key) {
                    self.rule(a, y, x - width / 2. - 0.172 - a, top - y, 0.14, stroke);
                }
                continue;
            }
            // Stay outside a stem on the slur side. A short grace slur ends beside the head.
            let anchor = |rise: f32| {
                let side = rise.signum();
                let head = if side < 0. { top } else { bottom };
                let k = usize::from(side > 0.);
                if signed[k] {
                    edges[k] + side * 0.35
                } else if side == dir
                    && rise.abs() >= 1.
                    && let Some(tip) = stem_tip
                {
                    tip + side * 0.91
                } else {
                    head + side * 1.28 * scale
                }
            };
            if span.start {
                let side = span.side.unwrap_or(if n.polyphonic { dir } else { -dir });
                let own = side * scale;
                let rise = if span.link.1 { CROSS_RISE } else { own };
                carry.open(span.link, x, anchor(rise), rise);
                if span.stroke == Stroke::Dashed {
                    carry.dashed.insert(span.link.0);
                }
            } else if let Some((from, y, rise)) = carry.close(span.link, x, anchor(CROSS_RISE)) {
                let beside = !up && rise > 0. && rise < 1.;
                let end = if beside { x - width / 2. - 0.11 } else { x };
                let dashed = carry.dashed.contains(&span.link.0);
                self.slur(carry.notes, [from, y, end, anchor(rise)], rise, dashed);
            }
        }
    }
    // Draw curves between staves after the staves have their final positions.
    fn cross_curves(
        &mut self,
        carry: &mut [Carry],
        bases: &[f32],
        open: &mut BTreeMap<u32, (f32, f32)>,
        left: f32,
        right: f32,
    ) {
        for (x, _) in open.values_mut() {
            *x = left;
        }
        let mut ends = vec![];
        for (c, base) in carry.iter_mut().zip(bases) {
            let own = c.cross.drain(..);
            ends.extend(own.map(|(id, start, x, y)| (id, start, x, y + base)));
        }
        ends.sort_by_key(|e| !e.1);
        for (id, start, x, y) in ends {
            if start {
                open.insert(id, (x, y));
            } else if let Some((from, h)) = open.remove(&id) {
                self.arc(from, h, x, y, CROSS_RISE);
            }
        }
        for &(x, y) in open.values() {
            self.arc(x, y, right, y, CROSS_RISE);
        }
    }
    // Draw cross-staff beams after both staves have their final positions.
    fn cross_beams(&mut self, row: &[Measure], bases: &[f32]) {
        groups(row, |g, i| {
            if g.len() < 2 {
                return;
            }
            let top = g.iter().map(|n| n.1.staff).min().unwrap();
            let bottom = g.iter().map(|n| n.1.staff).max().unwrap();
            use NotationMode::{Chant, Jianpu};
            let (m, n) = g[i];
            let stemless = |a: &Beamed| matches!(m.bar.staves[a.1.staff].mode, Jianpu | Chant);
            if top == bottom || g.iter().any(stemless) {
                return;
            }
            let y = (bases[top] + m.bar.staves[top].depth() + bases[bottom]) / 2.;
            let sx = |(m, n): Beamed| m.x(n) + stem_x(n.staff != top);
            for h in &n.heads {
                let a = bases[n.staff] + h.y;
                self.line(sx(g[i]), a, 0., y - a, font::STEM);
            }
            for (level, dx) in beams(g, i, sx) {
                self.line(sx(g[i]), y + level * 0.88, dx, 0., font::BEAM);
            }
        });
    }
}
