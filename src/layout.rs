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
        let mut x = 0.57;
        if !self.hide_clef {
            draw(x, self.clef_y(), self.clef);
            x += font::glyph(self.clef).0 + 0.53;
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
        x + 0.26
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
                let w = text_width(text, 2., false) / 2.;
                [-w, -0.8, w, 0.8]
            }
            Shape::Fret { text, .. } => {
                let w = tab::half_width(text);
                [-w, -0.7, w, 0.7]
            }
            Shape::Text { size, width, .. } => {
                let w = width / 2.;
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
            let width = match role {
                "verse" => spacing::verse_width,
                _ => text_width,
            };
            let shape = Shape::Text {
                text: text.into(),
                size,
                width: width(text, size, self.large_print),
                role,
                color: None,
            };
            self.put(x, y, shape);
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
                Some((near + far, top + 0.43 - low))
            })
            .collect();
        let steep = needs.iter().map(|(arch, need)| need / arch);
        let steep = steep.fold(rise.abs(), f32::max);
        let rise = steep.min((width / 4.).max(rise.abs()));
        let shift = needs.iter().map(|(arch, need)| need - arch * rise);
        let shift = dir * shift.fold(0., f32::max).min(2.63);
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
    pub(super) fn ring(&mut self, x: f32, y: f32, wide: f32, high: f32) {
        for (u, v) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] {
            let (a, b) = (wide * u, high * v);
            let handles = [(x + a, y + b * 0.55), (x + a * 0.55, y + b)];
            self.curve([(x + a, y), handles[0], handles[1], (x, y + b)], 6, 1.);
        }
    }
    fn dots(&mut self, x: f32, y: f32, count: usize) {
        for k in 0..count {
            let x = x + spacing::FIRST_DOT + k as f32 * spacing::DOT_STEP;
            self.put(x, y, Shape::Dot);
        }
    }
    fn tremolo(&mut self, x: f32, middle: f32, count: u8) {
        for k in 0..count {
            let y = middle + (k as f32 - (count - 1) as f32 / 2.) * STROKE_STEP;
            let (y, tilt) = (y + STROKE_TILT / 2., -STROKE_TILT);
            self.line(x - 0.8, y, 1.6, tilt, STROKE_WEIGHT);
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
    // Share the free height of a page among its staves and systems, then draw them.
    fn fill(
        &mut self,
        score: &Score,
        rows: Vec<System>,
        between: &mut BTreeMap<u32, (f32, f32)>,
        room: f32,
        most: (f32, f32),
    ) -> (f32, f32) {
        let last = rows.len() - 1;
        let gaps = (rows.len() * (self.staves - 1)) as f32;
        let unit = (room / (gaps + SYSTEM_SHARE * last as f32).max(1.)).max(0.);
        let mut inner = unit.min(most.0);
        // Curves between staves bend further as the staves part, so some lines need more than the gaps.
        let mut used;
        loop {
            let mut carry = between.clone();
            let frames = rows.iter().map(|row| {
                let frame = row.frame(score, self.large_print, &mut carry, inner);
                let [top, bottom] = row.reach(&frame, inner);
                bottom - top - row.depth
            });
            used = frames.sum::<f32>();
            if used <= room || inner < 0.01 {
                break;
            }
            inner /= 2.;
        }
        let outer = ((room - used).max(0.) / last.max(1) as f32).min(most.1);
        let mut spread = 0.;
        for (k, row) in rows.into_iter().enumerate() {
            let grown = inner * (self.staves - 1) as f32;
            let frame = row.frame(score, self.large_print, between, inner);
            let [top, bottom] = row.reach(&frame, inner);
            let (y, depth) = (row.y + spread, bottom - top);
            for ((staff, base), j) in row.staves.into_iter().zip(&row.bases).zip(0..) {
                self.append(staff, y - top + base + inner * j as f32, 1.);
            }
            self.append(frame, y - top, 1.);
            for (i, m) in row.measures.iter().enumerate() {
                let edge = if i == 0 { row.left } else { m.left };
                self.bars.push(Anchor {
                    ids: m.bar.ids.clone(),
                    count: m.bar.rests.max(1),
                    system: k,
                    x: edge,
                    y: y - top,
                    width: m.right - edge,
                    height: row.span + grown,
                });
            }
            self.systems.push((y, y + depth));
            self.height = self.height.max(y + depth + 1.);
            spread += depth - row.depth + outer;
        }
        (inner, outer)
    }
    fn append(&mut self, other: Page, dy: f32, size: f32) {
        let offset = self.items.len();
        for (start, end, key, strings) in other.groups {
            self.groups
                .push((offset + start, offset + end, key, strings));
        }
        for Item { x, y, mut shape } in other.items {
            match &mut shape {
                Shape::Glyph { scale: a, .. } => *a *= size,
                Shape::Text {
                    size: a, width: b, ..
                }
                | Shape::Line {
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
            (&score.subtitle, 1.65),
            (&score.composer, 1.1),
            (&words, 1.1),
            (&score.tuning, 1.47),
        ] {
            let size = self.pick(size, size.max(1.85));
            for line in spacing::wrap(s, size, self.width - 6., self.large_print) {
                y += (size * 0.83 + 0.49).max(below + size);
                below = size * 0.3;
                let size = size.min((self.width - 6.) / text_width(&line, 1., self.large_print));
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
            return y + below.max(0.42);
        }
        y += 0.3;
        let mut x = 3.;
        for (name, frets) in &score.frames {
            let w = (frets.len() as f32 + 1.).max(text_width(name, 1.5, self.large_print) + 1.);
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
        let size = self.pick(1.56, 1.85);
        let lines = spacing::wrap(rights, size, self.width - 6., self.large_print);
        let end = self.systems.last().map_or(0., |s| s.1);
        let room = lines.len() as f32 * size * LINE + 1.;
        self.height = self.height.max(end + 1. + room);
        for (line, i) in lines.iter().rev().zip(0..) {
            let y = self.height - 1. - i as f32 * size * LINE;
            let size = size.min((self.width - 6.) / text_width(line, 1., self.large_print));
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
                    self.line(x, top, 0., height, spacing::BARLINE);
                    for y in [top, bottom].into_iter().filter(|_| g.symbol == "square") {
                        self.line(x, y, left - x, 0., spacing::BARLINE);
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
        let (light, heavy) = (spacing::BARLINE, 0.51);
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
            self.caption(left + 3., 2.6, &label, 1.91, "tonic");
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
const CROSS_RISE: f32 = -1.37;
const ORNAMENT_ACCIDENTAL: f32 = 0.69;

// The least step between lines of text, in text sizes.
pub(super) const LINE: f32 = 1.29;
// The most each staff may move away from the one above, and how much more systems may.
const STAFF_SPREAD: f32 = 3.54;
const SYSTEM_SHARE: f32 = 5.5;
// From a word to the line that holds it, or that holds the word before.
const EXTENDER_GAP: f32 = 0.46;

struct Measure<'a> {
    bar: &'a Bar,
    left: f32,
    right: f32,
    key: f32,
    columns: BTreeMap<u32, f32>,
    clefs: &'a BTreeMap<(usize, u32), f32>,
}
impl Measure<'_> {
    fn x(&self, n: &Note) -> f32 {
        self.at(n.time) + n.dx
    }
    // Place a time between two columns in proportion.
    fn at(&self, t: u32) -> f32 {
        let place = |(&t, x): (&u32, &f32)| (t, self.left + x);
        let end = (self.bar.duration, self.right);
        let next = self.columns.range(t..).next().map_or(end, place);
        match self.columns.range(..t).next_back().map(place) {
            Some((from, x)) if from < t && t < next.0 => {
                x + (next.1 - x) * (t - from) as f32 / (next.0 - from) as f32
            }
            _ => next.1,
        }
    }
}
// A line of music whose staves have yet to be set on a page.
#[derive(Default)]
struct System<'a> {
    measures: Vec<Measure<'a>>,
    staves: Vec<Page>,
    bases: Vec<f32>,
    cross: Vec<Vec<(u32, bool, f32, f32)>>,
    left: f32,
    x: f32, // where curves from the last line resume
    y: f32,
    top: f32,
    depth: f32,
    span: f32,
}
impl System<'_> {
    // The top and bottom of the line and its frame, once the staves are `apart`.
    fn reach(&self, frame: &Page, apart: f32) -> [f32; 2] {
        let grown = apart * (self.bases.len() - 1) as f32;
        let line = [self.top, self.top + self.depth + grown];
        let bounds = frame.items.iter().map(Item::bounds);
        bounds.fold(line, |[top, bottom], [_, t, _, b]| {
            [top.min(t), bottom.max(b)]
        })
    }
    // Draw what joins the staves, with this much more room between them.
    fn frame(
        &self,
        score: &Score,
        large_print: bool,
        between: &mut BTreeMap<u32, (f32, f32)>,
        apart: f32,
    ) -> Page {
        let mut page = Page {
            large_print,
            ..Default::default()
        };
        let bases = self.bases.iter().zip(0..);
        let bases: Vec<f32> = bases.map(|(b, j)| b + apart * j as f32).collect();
        let (bases, left) = (&bases[..], self.left);
        let staves = &self.measures[0].bar.staves;
        let bottom = |j: usize| bases[j] + staves[j].depth();
        if bases.len() > 1 {
            page.line(left, 0., 0., bottom(bases.len() - 1), spacing::BARLINE);
        }
        for j in (1..bases.len()).filter(|j| staves[j - 1].grand) {
            page.glyph(
                left - 1.67,
                bottom(j),
                0xe000,
                (bottom(j) - bases[j - 1]) / 4.,
                "",
            );
            let top = bottom(j - 1);
            page.join(&self.measures, top, bases[j] - top);
        }
        page.groups(score, &self.measures, bases, left);
        page.cross_beams(&self.measures, bases);
        let right = self.measures.last().unwrap().right;
        page.cross_curves(&self.cross, bases, between, self.x, right);
        page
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
            offsets.push(edge + 0.88);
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
        let mut ahead = BTreeMap::new(); // the same curves, for lines not yet drawn
        let measure = |tight| -> Vec<_> {
            let bars = self.bars[..1].iter().chain(&self.bars).zip(&self.bars);
            bars.map(|(last, b)| b.spacing(last, large_print, tight))
                .collect()
        };
        let (loose, tight) = (measure(false), measure(true));
        let label_size = 1.74;
        let ensemble = self.bars[0].ids.len() > 1;
        let offsets = self.group_offsets(&self.bars[0]);
        let margin = 3. + (offsets.into_iter().fold(0., f32::max) - 1.).max(0.);
        let room = |names: &[String]| {
            names
                .iter()
                .filter(|s| ensemble && !s.is_empty())
                .map(|s| text_width(s, label_size, large_print) + 1.)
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
        let footer = |pages: &[Page]| match pages {
            [] if !self.rights.is_empty() => 3.,
            _ => 0.,
        };
        let mut rows: Vec<System> = vec![];
        // A short last page is no looser than the one before.
        let mut spread = (STAFF_SPREAD, STAFF_SPREAD * SYSTEM_SHARE);
        let end_of = |rows: &[System]| rows.last().map_or(0., |r| r.y + r.depth);
        while start < self.bars.len() {
            let end = next[start];
            let first = &self.bars[start];
            let left = margin + if start == 0 { indent } else { later };
            let x0 = left + first.prefix();
            let mut x = x0;
            let room = width - 3. - x;
            let mut spacing = &loose[start..end];
            if spacing::size(spacing) > room {
                spacing = &tight[start..end];
            }
            let mut tension = spacing::tension(spacing, room, f32::MAX).max(0.);
            if fixed.is_none()
                && self.figure_height == 0.
                && end == self.bars.len()
                && tension > 5.12
            {
                tension = 1.09;
            }
            let mut measures = vec![];
            for (bar, spacing) in self.bars[start..end].iter().zip(spacing) {
                let key = spacing.key;
                x += if measures.is_empty() { 0. } else { key };
                let (columns, size) = spacing.place(tension);
                let right = x + size;
                measures.push(Measure {
                    bar,
                    left: x,
                    right,
                    key,
                    columns,
                    clefs: &spacing.clefs,
                });
                x = right;
            }
            let mut previous: Option<Sky> = None;
            let mut base = 0.;
            let mut row = System {
                left,
                x: x0 - 0.56,
                ..Default::default()
            };
            let (mut top, mut bottom) = (0_f32, 0_f32);
            for (j, state) in carry.iter_mut().enumerate() {
                let mut staff = blank();
                staff.staff(first.staves[j], left, x);
                if left > margin {
                    let names = if start == 0 { &self.names } else { &self.short };
                    let room = left - margin;
                    let lines = spacing::wrap(&names[j], label_size, room, large_print);
                    let first = 2.5 - lines.len().saturating_sub(1) as f32 * label_size * 0.64;
                    for (k, line) in lines.iter().enumerate() {
                        let size = label_size.min(room / text_width(line, 1., large_print));
                        let y = first + k as f32 * label_size * LINE;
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
                let mut sized = blank();
                sized.append(staff, 0., s.size);
                for [_, t, _, b] in sized.items.iter().map(Item::bounds) {
                    (top, bottom) = (top.min(base + t), bottom.max(base + b));
                }
                row.bases.push(base);
                row.staves.push(sized);
                row.cross.push(std::mem::take(&mut state.cross));
            }
            row.measures = measures;
            row.span = (base + first.staves.last().unwrap().depth()).max(1.);
            // Curves between staves may reach past them.
            for [_, t, _, b] in row
                .frame(self, large_print, &mut ahead, 0.)
                .items
                .iter()
                .map(Item::bounds)
            {
                (top, bottom) = (top.min(t), bottom.max(b));
            }
            let depth = bottom.max(row.span) - top;
            let footer = footer(&pages);
            let full = y + depth + 1. + footer > height || options.breaks && first.new_page;
            if full && fixed.is_none() && !rows.is_empty() {
                let room = height - end_of(&rows) - 1. - footer;
                let most = (STAFF_SPREAD, 10.85);
                spread = p.fill(self, std::mem::take(&mut rows), &mut between, room, most);
                pages.push(p);
                p = blank();
                y = 1.5;
            }
            p.staves = first.staves.len();
            p.width = p.width.max(x + 3.);
            (row.y, row.top, row.depth) = (y, top, depth);
            rows.push(row);
            let gap = match (fixed, ensemble) {
                (Some(_), _) => 2.,
                (_, true) => 1.06,
                _ => 0.23,
            };
            y += depth + gap;
            start = end;
        }
        let room = match fixed {
            Some(_) => 0.,
            None => height - end_of(&rows) - 1. - footer(&pages),
        };
        p.fill(self, rows, &mut between, room, spread);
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
        let large = self.large_print;
        let size = spacing::lyric_size(large);
        let half = |l: &Lyric| l.half(size, large);
        let frets = carry.frets.values_mut().map(|v| &mut v.0);
        for from in frets.chain(carry.arcs.values_mut().map(|v| &mut v.0)) {
            *from = left - 0.51;
        }
        for (i, m) in row.iter().enumerate() {
            let b = m.bar;
            for &(staff, time, change) in &b.clefs {
                if staff == j && !change.hide_clef && s.mode != NotationMode::Jianpu {
                    let x = m.left + m.columns[&time] - m.clefs[&(j, time)];
                    self.glyph(x, change.clef_y(), change.clef, spacing::CLEF_CHANGE, "");
                }
            }
            if i > 0 {
                row[i - 1].bar.staves[j].new_key(b.staves[j], |x, y, code| {
                    self.glyph(m.left - m.key + x, y, code, 1., "");
                });
            }
            for (_, meter) in b.meters.iter().filter(|(staff, _)| *staff == j) {
                meter.place(|x, y, code| {
                    self.glyph(
                        m.left + spacing::METER + x,
                        s.height() / 2. + y,
                        code,
                        1.,
                        "",
                    )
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
            let (from, to) = (m.left + b.opening(), m.right - b.closing());
            let sign = match b.styles[j].0 {
                1 => Some((0xe500, (from + to) / 2.)),
                2 => Some((0xe501, m.right)),
                _ => None,
            };
            if let Some((code, x)) = sign {
                let width = font::glyph(code).0;
                let x = (x - width / 2.).min(right - width - 0.5);
                self.glyph(x, s.height() / 2., code, 1., "");
            }
            if b.rests > 1 {
                let x = from + spacing::REST_INSET;
                let w = to - x - spacing::REST_INSET;
                self.line(x, s.height() / 2., w, 0., 0.95);
                for e in [x, x + w] {
                    self.line(e, s.height() / 2. - 1., 0., 2., 0.14);
                }
                self.label(x + w / 2., -0.68, &b.rests.to_string(), 1.62);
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
                        let ends = mark.kind == "octave-shift" && mark.text == "stop";
                        let x = if ends {
                            last_head(&row[..=i], j, mark.time)
                        } else {
                            m.at(mark.time) + mark.dx
                        };
                        directions.push((x, mark));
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
        let mut verses = BTreeMap::<usize, Vec<(f32, &Lyric)>>::new();
        for (m, n) in visits.iter().map(|(group, i)| group[*i]) {
            for l in &n.lyrics {
                verses.entry(l.verse).or_default().push((m.x(n), l));
            }
        }
        // Words are told apart by where they are stored.
        let mut middles = BTreeMap::new();
        for row in verses.values_mut() {
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            let xs = spacing::words(row, size, large, right);
            middles.extend(row.iter().map(|w| std::ptr::from_ref(w.1)).zip(xs));
        }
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
                        e.to = middles[&std::ptr::from_ref(l)] - half(l);
                        e.open = false;
                    }
                } else if e.voice == n.voice {
                    if e.open && !sung && !n.heads.is_empty() {
                        e.to = x + 0.55;
                    }
                    let stop = lyric.is_some_and(|l| l.extend == Some(false));
                    e.open &= !(sung || stop || n.heads.is_empty());
                }
            }
            for l in &n.lyrics {
                let x = middles[&std::ptr::from_ref(l)];
                if l.hyphen || l.extend == Some(true) && !l.text.is_empty() {
                    let from = x + half(l) + if l.hyphen { 0. } else { EXTENDER_GAP };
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
            let (a, b) = (a - 0.29, b + 0.29);
            let dir = if below { 1. } else { -1. };
            let y = sky.edge(a, b, below) + dir * 1.27;
            let from = self.items.len();
            let (middle, size) = ((a + b) / 2., 1.75);
            let gap = if text.is_empty() { 0. } else { 0.58 };
            let half = text_width(text, size, self.large_print) / 2. + gap;
            // A bracket too narrow for its number would cross it.
            if bracket && a < middle - half {
                for (x, end) in [(a, middle - half), (b, middle + half)] {
                    self.line(x, y, end - x, 0., 0.12);
                    self.line(x, y, 0., -dir * 0.75, 0.12);
                }
            }
            self.label(middle, y + 0.5, text, size);
            sky.include(&self.items[from..]);
        }
        let baseline = sky.edge(left, right, true) + 1.83;
        let from = self.items.len();
        let step = if lyrics.iter().any(|(_, l)| l.dots != 0) {
            2.93
        } else {
            // Closer lines would push each other's words out of place.
            size * LINE
        };
        for &(x, l) in &lyrics {
            let y = baseline + l.verse as f32 * step;
            self.caption(x, y, &l.text, size, "verse");
            for i in 0..l.dots.unsigned_abs() {
                let d = 0.33 * i as f32;
                let dy = if l.dots > 0 { -1.47 - d } else { 0.5 + d };
                self.put(x, y + dy, Shape::Dot);
            }
        }
        for e in &carry.extenders {
            let y = baseline + e.verse as f32 * step;
            let gap = e.to - e.from;
            if !e.hyphen {
                // Stop before the next word, whichever voice sings it.
                let words = lyrics.iter().filter(|(_, l)| l.verse == e.verse);
                let words = words.filter(|(x, l)| x + half(l) > e.from);
                let ends = words.map(|(x, l)| x - half(l) - EXTENDER_GAP - e.from);
                let gap = ends.fold(gap, f32::min);
                if gap > 0.5 {
                    self.line(e.from, y, gap, 0., 0.13);
                }
            } else if e.open && e.from > left {
                self.line(e.from + 0.15, y - 0.72, 0.32, 0., 0.19);
            } else if gap > 0.5 {
                let count = (gap / 14.54).ceil();
                for k in 0..count as usize {
                    let x = e.from + gap * (k as f32 + 0.5) / count;
                    self.line(x - 0.16, y - 0.72, 0.32, 0., 0.19);
                }
            }
        }
        carry.extenders.retain(|e| e.open);
        sky.include(&self.items[from..]);
        self.directions(&mut sky, directions, &mut carry.lines, left, right);
        let y = sky.edge(left, right, false) - 1.86; // clear of the number, which hangs from the bracket
        let from = self.items.len();
        for m in endings {
            self.line(m.left, y, m.right - m.left, 0., 0.13);
            if !m.bar.ending.is_empty() {
                self.line(m.left, y, 0., 1.68, 0.13);
                self.label(m.left + 1., y + 1.68, &m.bar.ending, 1.53);
            }
        }
        sky.include(&self.items[from..]);
        self.stack_labels(&mut sky);
        // Number the first bar of every system but the first.
        if j == 0 && carry.started {
            let from = self.items.len();
            let (number, size) = (&row[0].bar.number, 1.22);
            let x = left - row[0].bar.prefix();
            let width = text_width(number, size, self.large_print);
            let y = sky.edge(x, x + width, false) - 0.45;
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
                    bottom - rect[1] + 0.36
                } else {
                    top - rect[3] - 0.36
                };
                rect = item.bounds();
            }
            labels.push(rect);
            sky.include(std::slice::from_ref(item));
        }
    }
}

type Beamed<'a> = (&'a Measure<'a>, &'a Note);

// From one beam to the next.
const BEAM_STEP: f32 = 0.88;
// Tremolo strokes stay as far from other ink as from one another.
const STROKE_STEP: f32 = 0.74;
const STROKE_TILT: f32 = 0.54;
const STROKE_WEIGHT: f32 = 0.4;
const STROKE_WHITE: f32 = STROKE_STEP - STROKE_WEIGHT;
fn stroke_pile(count: u8) -> f32 {
    (count - 1) as f32 * STROKE_STEP + STROKE_TILT + STROKE_WEIGHT
}

// The right edge of the last notes before a time in the last bar.
fn last_head(row: &[Measure], staff: usize, time: u32) -> f32 {
    let mut limit = time;
    for m in row.iter().rev() {
        let notes = m.bar.notes.iter();
        let before = notes.filter(|n| n.staff == staff && n.time < limit && !n.heads.is_empty());
        if let Some(n) = before.max_by_key(|n| n.time) {
            return m.x(n) + font::glyph(spacing::head(n.value)).0 / 2.;
        }
        limit = u32::MAX;
    }
    f32::MIN
}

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
        let shift = if n.polyphonic { dir * 1.84 } else { 0. };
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
        // Clear the notes above or below, and simultaneous stems on the same side.
        if n.polyphonic {
            let (above, below) = (0.98 - bounds[1], 0.98 + bounds[3]);
            let near = |a: &&Note| a.staff == n.staff && (m.x(a) - cx).abs() < half + 1.;
            let notes: Vec<_> = m.bar.notes.iter().filter(near).collect();
            let mut heads = vec![];
            for a in &notes {
                let facing = a.stem == Some(!up) && a.value > 0 && a.time == n.time;
                heads.extend(a.heads.iter().map(|h| (h.y, facing)));
            }
            heads.sort_by(|a, b| (a.0 * dir).total_cmp(&(b.0 * dir)));
            for (head, facing) in heads {
                // Another voice's stem runs from its head toward the rest, and to the middle line.
                let stem = 3.5_f32.max((head - center) * dir) + 1.5;
                let crosses = facing && (0. ..stem).contains(&((head - y) * dir));
                if crosses || y - head < above && head - y < below {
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
            self.dots(x + end + n.dots_dx + width / 2., h.y - raise, n.dots);
            if let Some(tie) = h.tie.1
                && let Some((from, y, r)) = carry.close(tie, cx - half, h.y - 0.44)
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
                let y = h.y + side * 0.44;
                match h.tie.0 {
                    Some(tie) => carry.open(tie, cx + half, y, side * 0.5),
                    None => self.arc(cx + half, y, cx + half + 2., y, side * 0.5),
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
        let mut over = high.min(0.) - 0.78;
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
            let mut length = (3.21 + levels as f32 * BEAM_STEP) * scale;
            // Tremolo strokes need room between the heads and the beams.
            let hung = |value: i8| match value - 3 {
                more @ 0.. if grouped => {
                    (font::BEAM + more as f32 * BEAM_STEP) * scale + STROKE_WHITE
                }
                0.. => {
                    let [_, top, _, bottom] = font::glyph(n.flag(up)).2;
                    top.abs().max(bottom.abs()) * scale + STROKE_WHITE
                }
                _ => 0.,
            };
            let most = group.iter().map(|a| a.1.strokes()).max().unwrap();
            if most > 0 {
                length = length.max(
                    0.5 + STROKE_WHITE
                        + stroke_pile(most)
                        + hung(depth)
                        + (slope * span / 2.).abs(),
                );
            }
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
            let count = n.strokes();
            if count > 0 {
                let head = if up { top } else { bottom } + dir * 0.5;
                let middle = (dir * (tip - head) - hung(n.value)) / 2.;
                let middle = head + dir * middle.max(STROKE_WHITE + stroke_pile(count) / 2.);
                self.tremolo(sx, middle, count);
            }
            over = over.min(tip - 0.78);
            if !grouped && n.value >= 3 {
                let flag = n.flag(up);
                self.glyph(sx - font::STEM * scale / 2., tip, flag, scale, "");
                over = over.min(tip + font::glyph(flag).2[1] * scale - 0.35);
            }
            let spread = |x: f32| match a.1.fan {
                None => 1.,
                Some(true) => (x - start) / span.max(1.),
                Some(false) => 1. - (x - start) / span.max(1.),
            };
            for (level, dx) in beams(group, i, |(m, a)| m.x(a)) {
                let drop = |x| dir * (font::BEAM / 2. + level * BEAM_STEP * spread(x)) * scale;
                let y = tip - drop(x);
                let rise = tip + dx * slope - drop(x + dx) - y;
                self.line(sx, y, dx, rise, font::BEAM * scale);
            }
            if let Some((_, next)) = group.get(i + 1).filter(|_| !n.grace) {
                let more = (n.value.min(next.value) - 3).max(0) as f32;
                let edge = tip - dir * (font::BEAM + more * BEAM_STEP) * scale;
                carry.beams.insert(n.voice, (sx, edge, slope, -dir));
            } else if !n.grace {
                carry.beams.remove(&n.voice);
            }
            if n.grace_slash {
                self.line(sx - 0.71, tip - dir * 1.6, 1.54, -0.85, 0.156);
            }
        }
        // Without a stem, tremolo strokes stand beyond the head.
        let count = n.strokes();
        if count > 0 && !n.has_stem() && !n.heads.is_empty() {
            let head = if up { top - 0.5 } else { bottom + 0.5 };
            let middle = head + dir * (STROKE_WHITE + stroke_pile(count) / 2.);
            self.tremolo(x, middle, count);
            over = over.min(middle - stroke_pile(count) / 2. - 0.24);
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
                    let y = (y + h - rise) / 2. - dir * (0.61 + k as f32 * BEAM_STEP);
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
            let mut y = edges[k] + side * (0.5 + (b - t) / 2.);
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
        over = over.min(edges[0] - 0.47);
        let mut beside = x;
        for &(g, _) in n.marks.iter().filter(|m| !articulation(m)) {
            let wide = font::glyph(g).0;
            let from = self.items.len();
            match g {
                // An accidental follows its ornament.
                0xe260..=0xe283 | 0xe440..=0xe461 => {
                    self.glyph(beside + 0.3, over + 1.13, g, ORNAMENT_ACCIDENTAL, "");
                    carry.signs.last_mut().unwrap().0.end += 1;
                }
                // A pause follows its note, above any beam.
                0xe4ce | 0xe4d1 => {
                    let beam = stem_tip.filter(|_| up && group.len() > 1);
                    let y = beam.unwrap_or(0.).min(0.) - 0.42;
                    self.glyph(x + width / 2. + spacing::PAUSE_GAP, y, g, 1., "");
                }
                0xe4c1 | 0xe4c5 | 0xe4c7 | 0xe662 | 0xe665 => {
                    let tip = stem_tip.unwrap_or(height).max(edges[1]);
                    self.glyph(x - wide / 2., low.max(tip).max(height) + 0.99, g, 1., "");
                    carry.signs.push((from..from + 1, true, false));
                }
                // Slides into and out of a note stand beside its top head.
                0xe5d0 | 0xe5e0 => {
                    self.glyph(x - n.left_extent() - wide - 0.188, top, g, 1., "");
                }
                0xe5d5 | 0xe5d7 => {
                    let dots = spacing::dots(n.dots);
                    self.glyph(x + end + width / 2. + dots + 0.188, top, g, 1., "");
                }
                _ => {
                    self.glyph(x - wide / 2., over, g, 1., "");
                    carry.signs.push((from..from + 1, false, beside != x));
                    over -= 1.8;
                    beside = x + wide / 2.;
                }
            }
        }
        for span in &n.spans {
            if span.glissando {
                let key = span.link.0;
                if span.start {
                    let from = x + width / 2. + 0.2;
                    carry.glissandi.insert(key, (from, top, span.stroke));
                } else if let Some((a, y, stroke)) = carry.glissandi.remove(&key) {
                    self.rule(a, y, x - width / 2. - 0.2 - a, top - y, 0.14, stroke);
                }
                continue;
            }
            // Stay outside a stem on the slur side. A short grace slur ends beside the head.
            let anchor = |rise: f32| {
                let side = rise.signum();
                let head = if side < 0. { top } else { bottom };
                let k = usize::from(side > 0.);
                if signed[k] {
                    edges[k] + side * 0.29
                } else if side == dir
                    && rise.abs() >= 1.
                    && let Some(tip) = stem_tip
                {
                    tip + side * 0.79
                } else {
                    head + side * 1.11 * scale
                }
            };
            if span.start {
                let side = span.side.unwrap_or(if n.polyphonic { dir } else { -dir });
                let own = side * 1.02 * scale;
                let rise = if span.link.1 { CROSS_RISE } else { own };
                carry.open(span.link, x, anchor(rise), rise);
                if span.stroke == Stroke::Dashed {
                    carry.dashed.insert(span.link.0);
                }
            } else if let Some((from, y, rise)) = carry.close(span.link, x, anchor(CROSS_RISE)) {
                let beside = !up && rise > 0. && rise < 1.;
                let end = if beside { x - width / 2. - 0.112 } else { x };
                let dashed = carry.dashed.contains(&span.link.0);
                self.slur(carry.notes, [from, y, end, anchor(rise)], rise, dashed);
            }
        }
    }
    // Draw curves between staves after the staves have their final positions.
    fn cross_curves(
        &mut self,
        cross: &[Vec<(u32, bool, f32, f32)>],
        bases: &[f32],
        open: &mut BTreeMap<u32, (f32, f32)>,
        left: f32,
        right: f32,
    ) {
        for (x, _) in open.values_mut() {
            *x = left;
        }
        let mut ends = vec![];
        for (own, base) in cross.iter().zip(bases) {
            ends.extend(
                own.iter()
                    .map(|&(id, start, x, y)| (id, start, x, y + base)),
            );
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
                self.line(sx(g[i]), y + level * BEAM_STEP, dx, 0., font::BEAM);
            }
        });
    }
}
