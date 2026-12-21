use super::{
    marks::{Lines, Sky},
    spacing::{stem_x, text_width},
    *,
};
use std::collections::BTreeMap;

impl Staff {
    // Diatonic steps from C0 to the top line. Notes and key signatures share this origin.
    pub(super) fn top_pitch(self) -> i16 {
        let clef_pitch = match self.clef {
            0xe062 => 24,
            0xe064 => 17,
            0xe065 => 31,
            0xe05c => 28,
            0xe052 => 25,
            0xe053 => 39,
            _ => 32,
        };
        clef_pitch + 2 * (i16::from(self.lines) - i16::from(self.line))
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
            return 6.5;
        }
        if self.strings > 0 {
            draw(0.35, self.height() / 2., self.clef);
            return 1.35 + font::glyph(self.clef).0;
        }
        let cy = self.clef_y();
        let clef = match (self.mode, self.clef) {
            (NotationMode::Chant, 0xe05c) => 0xe906,
            (NotationMode::Chant, 0xe062) => 0xe902,
            _ => self.clef,
        };
        draw(0.5, cy, clef);
        let mut x = 0.5 + font::glyph(clef).0 + 0.7;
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
        x + 0.4
    }
}

impl Item {
    /// Conservative ink bounds, [left, top, right, bottom] in staff spaces.
    pub fn bounds(&self) -> [f32; 4] {
        let [l, t, r, b] = match &self.shape {
            Shape::Glyph { code, scale, .. } => font::glyph(*code).2.map(|v| v * scale),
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
                [-w, -1.3, w, 1.3]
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
                dy.min(0.) + rise.min(0.) - 0.2,
                *width,
                dy.max(0.) + rise.max(0.) + 0.2,
            ],
            Shape::Dot => [-0.18, -0.18, 0.18, 0.18],
        };
        [self.x + l, self.y + t, self.x + r, self.y + b]
    }
}
impl Page {
    pub(super) fn put(&mut self, x: f32, y: f32, shape: Shape) {
        self.items.push(Item { x, y, shape });
    }
    pub(super) fn line(&mut self, x: f32, y: f32, dx: f32, dy: f32, weight: f32) {
        let weight = if self.large_print {
            weight.max(0.19)
        } else {
            weight
        };
        self.put(x, y, Shape::Line { dx, dy, weight });
    }
    pub(super) fn glyph(&mut self, x: f32, y: f32, code: u16, scale: f32, id: &str) {
        self.put(
            x,
            y,
            Shape::Glyph {
                code,
                color: None,
                scale,
                id: id.into(),
            },
        );
    }
    pub(super) fn label(&mut self, x: f32, y: f32, text: &str, size: f32) {
        self.caption(x, y, text, size, "");
    }
    pub(super) fn caption(&mut self, x: f32, y: f32, text: &str, size: f32, role: &'static str) {
        if !text.is_empty() {
            self.put(
                x,
                y,
                Shape::Text {
                    text: text.into(),
                    size: if self.large_print {
                        size.max(1.85)
                    } else {
                        size
                    },
                    role,
                },
            );
        }
    }
    pub(super) fn arc(&mut self, x: f32, y: f32, end: f32, to: f32, rise: f32) {
        if end > x {
            self.put(
                x,
                y,
                Shape::Arc {
                    width: end - x,
                    dy: to - y,
                    rise,
                },
            );
        }
    }
    fn append(&mut self, other: Page, dy: f32) {
        let offset = self.items.len();
        self.groups.extend(
            other
                .groups
                .into_iter()
                .map(|(a, b, k, n)| (offset + a, offset + b, k, n)),
        );
        self.items.extend(other.items.into_iter().map(|mut i| {
            i.y += dy;
            i
        }));
        self.bars.extend(other.bars.into_iter().map(|mut b| {
            b.y += dy;
            b
        }));
    }
    fn header(&mut self, score: &Score) -> f32 {
        let mut y = 1.;
        for (s, size) in [
            (&score.title, 3.),
            (&score.composer, 1.6),
            (&score.tuning, 1.45),
        ] {
            let mut line = String::new();
            for word in s.split_whitespace().chain([""]) {
                if !line.is_empty()
                    && (word.is_empty()
                        || text_width(&line, size) + text_width(word, size) + size
                            > self.width - 6.)
                {
                    y += size * 1.35 + 0.45;
                    self.label(
                        self.width / 2.,
                        y,
                        &line,
                        size.min(size * (self.width - 6.) / text_width(&line, size)),
                    );
                    line.clear();
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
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
        let mut x = 3.;
        for (name, frets) in &score.frames {
            let w = (frets.len() as f32 + 1.).max(text_width(name, 1.5) + 1.);
            if x + w > self.width - 2. {
                x = 3.;
                y += 10.;
            }
            let left = x + (w - frets.len() as f32 + 1.) / 2.;
            self.label(x + w / 2., y + 2.6, name, 1.5);
            let first = frets.iter().copied().filter(|&f| f > 0).min().unwrap_or(1);
            let start = if frets.iter().any(|&f| f > 5) {
                first
            } else {
                1
            };
            if start > 1 {
                self.label(left - 1., y + 5., &start.to_string(), 1.);
            }
            for k in 0..=5 {
                self.line(
                    left,
                    y + 4. + k as f32,
                    frets.len() as f32 - 1.,
                    0.,
                    if k == 0 && start == 1 { 0.25 } else { 0.09 },
                );
            }
            for (j, &f) in frets.iter().enumerate() {
                let at = left + j as f32;
                self.line(at, y + 4., 0., 5., 0.09);
                if f <= 0 {
                    self.label(at, y + 3.8, if f == 0 { "o" } else { "×" }, 1.1);
                } else if f - start < 5 {
                    self.put(at, y + 4.5 + (f - start) as f32, Shape::Dot);
                }
            }
            x += w;
        }
        if !score.frames.is_empty() {
            y += 9.;
        }
        y + 2.
    }
    fn barline(&mut self, x: f32, style: &str, height: f32) {
        if style == "none" {
            return;
        }
        let (y, height) = if height == 0. {
            (-1., 2.)
        } else {
            (0., height)
        };
        let dir = if style == "start" { 1. } else { -1. };
        if matches!(style, "start" | "repeat") {
            for d in [height / 2. - 0.5, height / 2. + 0.5] {
                self.put(x + dir * 1.45, y + d, Shape::Dot);
            }
        }
        let heavy = matches!(style, "start" | "repeat" | "light-heavy");
        if heavy || style == "light-light" {
            self.line(x + dir * 0.8, y, 0., height, 0.16);
        }
        self.line(x, y, 0., height, if heavy { 0.5 } else { 0.16 });
    }
    fn staff(&mut self, s: Staff, left: f32, right: f32) {
        if s.chart() {
            self.barline(left, "", 4.);
            return;
        }
        if s.mode == NotationMode::Jianpu {
            let i = s.tonic();
            self.caption(
                left + 2.6,
                2.6,
                &format!("1={}", views::pitch_name(i, s.alter(i))),
                1.6,
                "tonic",
            );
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
    pub(super) frets: BTreeMap<(u8, i16), (f32, i16)>,
    pub(super) arcs: BTreeMap<(u8, Option<i16>), (f32, f32, f32)>,
    lines: Lines,
    ending: bool,
}
struct Measure<'a> {
    bar: &'a Bar,
    left: f32,
    right: f32,
    columns: &'a spacing::Spacing,
    tension: f32,
}
impl Measure<'_> {
    fn at(&self, t: u32) -> f32 {
        self.columns
            .x
            .range(t..)
            .next()
            .map_or(self.right, |(_, col)| {
                self.left + col.note + col.spring * self.tension
            })
    }
}
impl Score {
    /// Paginate in staff spaces. A system that cannot fit expands the page.
    pub fn layout(&self, width: f32, height: f32) -> Vec<Page> {
        self.layout_with(width, height, &LayoutOptions::default())
    }

    /// One tightly cropped, untitled image with a fixed maximum number of bars per line.
    pub fn excerpt(&self, width: f32, bars_per_line: usize) -> Page {
        self.excerpt_with(width, bars_per_line, &LayoutOptions::default())
    }

    /// Keep the first `bars` printed bars, always retaining at least one.
    pub fn truncate(&mut self, bars: usize) {
        self.bars.truncate(bars.max(1));
    }

    pub(super) fn pages(
        &self,
        width: f32,
        height: f32,
        fixed: Option<usize>,
        large_print: bool,
    ) -> Vec<Page> {
        let scale = if large_print { 1.5 } else { 1. };
        let (width, height) = (width / scale, height / scale);
        let (width, height) = (width.clamp(32., 4096.).max(32.), height.max(24.));
        let blank = || Page {
            large_print,
            width,
            height,
            ..Default::default()
        };
        let mut p = blank();
        let mut pages = vec![];
        let mut y = if fixed.is_none() { p.header(self) } else { 0.6 };
        let mut carry: Vec<_> = self.names.iter().map(|_| Carry::default()).collect();
        let spacing: Vec<_> = self.bars.iter().map(|b| b.spacing(large_print)).collect();
        let room = |names: &[String]| {
            if self.bars[0].ids.len() > 1 {
                names
                    .iter()
                    .filter(|s| !s.is_empty())
                    .map(|s| text_width(s, 1.4) + 0.5)
                    .fold(0., f32::max)
                    .min(width * 0.3)
            } else {
                0.
            }
        };
        let indent = room(&self.names);
        let later = room(&self.short);
        let next = match fixed {
            Some(limit) => {
                // Only scan from actual line starts, even when the whole score fits on one line.
                let mut next = vec![0; self.bars.len()];
                let mut start = 0;
                for run in self.bars.chunk_by(|a, b| a.staves == b.staves) {
                    for line in run.chunks(limit) {
                        next[start] = start + line.len();
                        start += line.len();
                    }
                }
                next
            }
            None => spacing::breaks(&self.bars, &spacing, width - 6. - later, indent - later),
        };
        let mut start = 0;
        while start < self.bars.len() {
            let end = next[start];
            let first = &self.bars[start];
            let left = 3. + if start == 0 { indent } else { later };
            let x0 = left + first.prefix();
            let mut x = x0;
            let min: f32 = spacing[start..end].iter().map(|s| s.min).sum();
            let spring: f32 = spacing[start..end].iter().map(|s| s.spring).sum();
            let mut tension = ((width - 3. - x - min) / spring).max(0.);
            if fixed.is_none()
                && self.figure_height == 0.
                && end == self.bars.len()
                && tension > 2.5
            {
                tension = 1.;
            }
            let mut row = Page {
                large_print,
                ..Page::default()
            };
            let mut measures = vec![];
            for i in start..end {
                let bar = &self.bars[i];
                let columns = &spacing[i];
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
                let mut staff = Page {
                    large_print,
                    ..Page::default()
                };
                staff.staff(first.staves[j], left, x);
                if left > 3. {
                    let name = if start == 0 {
                        &self.names[j]
                    } else {
                        &self.short[j]
                    };
                    let size = 1.4_f32.min((left - 2.) / text_width(name, 1.).max(1.));
                    staff.caption(left / 2., 2.5, name, size, "label");
                }
                let sky = staff.music(j, &measures, state);
                let s = first.staves[j];
                staff.groups.push((0, staff.items.len(), s.key, s.strings));
                if let Some(prev) = previous {
                    let ensemble = first.ids.len() > 1 && fixed.is_none();
                    base += prev.gap(&sky).max(if ensemble { 13. } else { 9. })
                        + if large_print { 1.5 } else { 0. };
                }
                previous = Some(sky);
                bases.push(base);
                row.append(staff, base);
            }
            let span = (base + first.staves.last().unwrap().height()).max(1.);
            if bases.len() > 1 {
                row.line(left, 0., 0., span, 0.18);
            }
            for (j, pair) in bases.windows(2).enumerate() {
                if first.staves[j].grand {
                    let bottom = pair[1] + first.staves[j + 1].height();
                    let top = pair[0] + first.staves[j].height();
                    row.glyph(left - 1.6, bottom, 0xe000, (bottom - pair[0]) / 4., "");
                    for m in &measures {
                        row.line(m.right, top, 0., pair[1] - top, 0.16);
                    }
                }
            }
            for m in &measures {
                row.cross_beams(m, &bases);
            }
            let (top, bottom) = row.items.iter().fold((0_f32, span), |(t, b), i| {
                let v = i.bounds();
                (t.min(v[1]), b.max(v[3]))
            });
            let depth = bottom - top;
            if y + depth + 1. > height && !p.systems.is_empty() {
                pages.push(p);
                p = blank();
                y = 1.5;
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
            p.append(row, y - top);
            y += depth
                + if fixed.is_some() {
                    2.
                } else if first.ids.len() > 1 {
                    7.
                } else {
                    4.
                };
            start = end;
        }
        pages.push(p);
        pages
    }
}

impl Page {
    fn meter(&mut self, meter: Meter, cx: f32, cy: f32) {
        match meter {
            Meter::Symbol(code) => self.glyph(cx - font::glyph(code).0 / 2., cy, code, 1., ""),
            Meter::Numbers(beats, unit) => {
                let advance = font::glyph(0xe080).0;
                for (value, y) in [(beats, cy - 1.), (unit, cy + 1.)] {
                    let digits = value.to_string();
                    let left = cx - advance * digits.len() as f32 / 2.;
                    for (i, digit) in digits.bytes().enumerate() {
                        let code = 0xe080 + u16::from(digit - b'0');
                        self.glyph(left + i as f32 * advance, y, code, 1., "");
                    }
                }
            }
        }
    }

    fn music(&mut self, j: usize, row: &[Measure], carry: &mut Carry) -> Sky {
        let left = row[0].left;
        let right = row.last().unwrap().right;
        let s = row[0].bar.staves[j];
        let mut directions = vec![];
        let mut lyrics = vec![];
        let mut endings = vec![];
        for (from, _) in carry.frets.values_mut() {
            *from = left - 0.6;
        }
        for (from, _, _) in carry.arcs.values_mut() {
            *from = left - 0.6;
        }
        for m in row {
            let b = m.bar;
            for &(staff, time, change) in &b.clefs {
                if staff == j && s.mode != NotationMode::Jianpu {
                    let col = &m.columns.x[&time];
                    let x = m.left + col.clef + col.spring * m.tension;
                    self.glyph(x, change.clef_y(), change.clef, 0.75, "");
                }
            }
            if let Some(meter) = b.meter {
                self.meter(meter, m.left + b.meter_width() / 2., s.height() / 2.);
            }
            if b.repeat {
                self.barline(m.left + b.meter_width(), "start", s.height());
            }
            self.barline(m.right, &b.end, s.height());
            if b.styles[j].0 > 0 {
                let code = if b.styles[j].0 == 1 { 0xe500 } else { 0xe501 };
                self.glyph(
                    (m.left + m.right - font::glyph(code).0) / 2.,
                    s.height() / 2.,
                    code,
                    1.,
                    "",
                );
            }
            if b.rests > 1 {
                let x = m.left + b.meter_width() + 0.65;
                let w = m.right - x - 0.65;
                self.line(x, s.height() / 2., w, 0., 0.9);
                for e in [x, x + w] {
                    self.line(e, s.height() / 2. - 1., 0., 2., 0.14);
                }
                self.label(x + w / 2., -0.55, &b.rests.to_string(), 1.7);
            }
            if j == 0 && (carry.ending || !b.ending.is_empty()) {
                endings.push(m);
                carry.ending = !b.stop_ending;
            }
            for mark in &b.marks {
                if mark.staff == j {
                    if s.chart() && matches!(mark.kind.as_str(), "harmony" | "implied") {
                        self.caption(m.at(mark.time), 2.75, &mark.text, 2.2, "harm");
                    } else {
                        directions.push((m.at(mark.time), mark));
                    }
                }
            }
            for group in groups(&b.notes) {
                for (i, n) in group.iter().enumerate().filter(|(_, a)| a.staff == j) {
                    let x = m.at(n.time) + n.dx;
                    if s.mode == NotationMode::Jianpu {
                        self.digits(n, x, s, carry);
                    } else if s.strings > 0 {
                        let next = group.get(i + 1).map(|a| (m.at(a.time), a.value));
                        self.tab_note(n, x, s, next, carry);
                    } else {
                        self.note(i, x, group, m, carry);
                    }
                    for (verse, s, dots) in &n.lyrics {
                        lyrics.push((x, *verse, s, *dots));
                    }
                }
            }
        }
        if s.strings > 0 {
            self.strings(s, left - row[0].bar.prefix(), right);
        }
        for &(x, h, rise) in carry.arcs.values() {
            self.arc(x, h, right, h, rise);
        }
        let mut sky = self.music_skyline();
        let baseline = sky.edge(left, right, true) + 2.2;
        let from = self.items.len();
        let dotted = lyrics.iter().any(|v| v.3 != 0);
        for (x, verse, s, dots) in lyrics {
            let y = baseline
                + verse as f32
                    * if dotted {
                        3.2
                    } else if self.large_print {
                        2.6
                    } else {
                        2.
                    };
            self.caption(x, y, s, 1.55, "verse");
            for i in 0..dots.unsigned_abs() {
                let d = 0.35 * i as f32;
                self.put(
                    x,
                    if dots > 0 { y - 1.55 - d } else { y + 0.5 + d },
                    Shape::Dot,
                );
            }
        }
        sky.include(&self.items[from..]);
        self.directions(&mut sky, directions, &mut carry.lines, left, right);
        let y = sky.edge(left, right, false) - 2.4;
        let from = self.items.len();
        for m in endings {
            self.line(m.left, y, m.right - m.left, 0., 0.13);
            if !m.bar.ending.is_empty() {
                self.line(m.left, y, 0., 1.5, 0.13);
                self.label(m.left + 1., y + 1.5, &m.bar.ending, 1.4);
            }
        }
        sky.include(&self.items[from..]);
        self.stack_labels(&mut sky);
        sky
    }

    fn music_skyline(&mut self) -> Sky {
        let mut sky = Sky::default();
        let mut ornaments = vec![];
        for item in &mut self.items {
            match item.shape {
                Shape::Arc { .. } => {}
                Shape::Glyph {
                    code: 0xe566..=0xe56d,
                    ..
                } => ornaments.push(item),
                _ => sky.include(std::slice::from_ref(item)),
            }
        }
        // Position all ornaments against the stems first so neighbors in one bin stay level.
        for item in &mut ornaments {
            let [l, _, r, b] = item.bounds();
            item.y -= (b + 0.25 - sky.edge(l, r, false)).max(0.);
        }
        for item in ornaments {
            sky.include(std::slice::from_ref(item));
        }
        // Lift slurs over beams and ornaments without changing their slope.
        for item in &mut self.items {
            if let Shape::Arc { width, dy, rise } = &item.shape {
                if *rise < -1. && *width > 3. {
                    let top = sky.edge(item.x + 1., item.x + width - 1., false);
                    item.y = item.y.min(top - 0.45 - dy.max(0.));
                }
                sky.include(std::slice::from_ref(item));
            }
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
                    bottom - rect[1] + 0.2
                } else {
                    top - rect[3] - 0.2
                };
                rect = item.bounds();
            }
            labels.push(rect);
            sky.include(std::slice::from_ref(item));
        }
    }
}

fn groups(mut notes: &[Note]) -> impl Iterator<Item = &[Note]> {
    std::iter::from_fn(move || {
        let first = notes.first()?;
        let len = if first.beam == "begin" {
            1 + notes[1..]
                .iter()
                .take_while(|a| {
                    a.voice == first.voice && matches!(a.beam.as_str(), "continue" | "end")
                })
                .count()
        } else {
            1
        };
        let group = &notes[..len];
        notes = &notes[len..];
        Some(group)
    })
}

impl Page {
    fn note(&mut self, i: usize, x: f32, group: &[Note], m: &Measure, carry: &mut Carry) {
        let n = &group[i];
        let staff = m.bar.staves[n.staff];
        let height = staff.height();
        let mut high = height;
        let mut low = 0_f32;
        for h in group.iter().flat_map(|v| &v.heads) {
            high = high.min(h.y);
            low = low.max(h.y);
        }
        let up = group[0].stem.unwrap_or(high + low > height);
        let dir = if up { -1. } else { 1. };
        let scale = n.scale();
        if n.heads.is_empty() {
            let mut y = if n.value == 0 {
                (height / 2. - 1.).max(0.)
            } else {
                height / 2.
            };
            if n.stem.is_some() {
                y += dir * 1.5;
                for h in m
                    .bar
                    .notes
                    .iter()
                    .filter(|a| a.staff == n.staff && a.time == n.time)
                    .flat_map(|a| &a.heads)
                {
                    if (y - h.y) * dir < 3.25 {
                        y = h.y + dir * 3.25;
                    }
                }
            }
            let cx = if n.value == 0 {
                (m.left + m.bar.meter_width() + m.right) / 2.
            } else {
                x
            };
            let half = font::glyph(n.rest()).0 / 2.;
            self.glyph(cx - half, y, n.rest(), 1., &n.id);
            for k in 0..n.dots {
                self.put(cx + half + 0.5 + k as f32 * 0.52, y - 0.5, Shape::Dot);
            }
        }
        let code = n.head();
        let width = font::glyph(code).0 * scale;
        let end = n.heads.iter().map(|h| h.dx).fold(0., f32::max);
        for h in &n.heads {
            let cx = x + h.dx;
            let symbol = h.symbol.unwrap_or(code);
            let half = font::glyph(symbol).0 * scale / 2.;
            let ledger = half + spacing::LEDGER_EXTENSION * scale;
            let edge = h.y.clamp(0., height);
            for l in 1..=(h.y - edge).abs() as i32 {
                self.line(
                    cx - ledger,
                    edge + (h.y - edge).signum() * l as f32,
                    2. * ledger,
                    0.,
                    font::LEGERLINE,
                );
            }
            if let Some(g) = h.accidental {
                self.glyph(x + h.accidental_x, h.y, g, scale, "");
            }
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
            for k in 0..n.dots {
                self.put(
                    x + end + width / 2. + 0.5 + k as f32 * 0.52,
                    h.y - if h.y.fract() == 0. { 0.5 } else { 0. },
                    Shape::Dot,
                );
            }
            let key = (n.voice, Some((h.y * 2.) as i16));
            if h.tie.1
                && let Some((from, y, r)) = carry.arcs.remove(&key)
            {
                self.arc(from, y, cx - half, y, r);
            }
            if h.tie.0 {
                let side = if n.heads.len() > 1 && h.y < (high + low) / 2. {
                    -1.
                } else {
                    -dir
                };
                carry
                    .arcs
                    .insert(key, (cx + half, h.y + side * 0.35, side * 0.7));
            }
        }
        let cross = group.iter().any(|v| v.staff != n.staff);
        let mut over = high.min(0.) - 0.85;
        if staff.mode == NotationMode::Chant {
            return;
        }
        if !cross && n.value > 0 && !n.heads.is_empty() && !m.bar.styles[n.staff].1 {
            let sx = x + stem_x(up) * scale;
            let sy = n
                .heads
                .iter()
                .map(|h| h.y + font::stem_y(h.symbol.unwrap_or(code), up) * scale)
                .reduce(if up { f32::max } else { f32::min })
                .unwrap();
            let pitch = |a: &Note| a.heads.first().map_or(2., |h| h.y);
            let a = &group[0];
            let z = group.last().unwrap();
            let span = m.at(z.time) - m.at(a.time);
            let rise = ((pitch(z) - pitch(a)) * 0.4).clamp(-0.9, 0.9);
            let slope = (rise / span.max(1.)).clamp(-0.22, 0.22);
            let tip = if n.grace {
                sy + dir * 2.4
            } else {
                let y = if up { high - 3.5 } else { low + 3.5 };
                (y * 4.).round() / 4. + slope * (x - m.at(a.time) - span / 2.)
            };
            self.line(sx, sy, 0., tip - sy, font::STEM * scale);
            over = over.min(tip - 0.85);
            if group.len() == 1 && n.value >= 3 {
                let flag = n.flag(up);
                self.glyph(sx - font::STEM * scale / 2., tip, flag, scale, "");
                over = over.min(tip + font::glyph(flag).2[1] * scale - 0.35);
            }
            if group.len() > 1 {
                for level in 3..=n.value {
                    let dx = if let Some(next) = group.get(i + 1).filter(|a| a.value >= level) {
                        m.at(next.time) - x
                    } else if i > 0 && group[i - 1].value >= level {
                        continue;
                    } else if i == 0 {
                        1.
                    } else {
                        -1.
                    };
                    self.line(
                        sx,
                        tip - dir * (font::BEAM / 2. + (level - 3) as f32 * 0.75),
                        dx,
                        dx * slope,
                        font::BEAM,
                    );
                }
            }
            if n.grace_slash {
                self.line(sx - 0.55, tip - dir * 1.6, 1.2, -0.8, 0.1);
            }
        }
        for &g in &n.marks {
            self.glyph(x - font::glyph(g).0 / 2., over, g, 1., "");
            over -= 1.6;
        }
        if !n.tuplet.is_empty() {
            self.label(
                (x + m.at(group.last().unwrap().time)) / 2.,
                over,
                &n.tuplet,
                1.45,
            );
            over -= 1.6;
        }
        let key = (n.voice, None);
        if n.slur.1
            && let Some((from, y, r)) = carry.arcs.remove(&key)
        {
            self.arc(from, y, x, over, r);
        }
        if n.slur.0 {
            carry.arcs.insert(key, (x, over, -1.2));
        }
    }
    // Cross-staff beams depend on the final skyline gap, not provisional staff positions.
    fn cross_beams(&mut self, m: &Measure, bases: &[f32]) {
        for g in groups(&m.bar.notes) {
            let top = g.iter().map(|n| n.staff).min().unwrap();
            let bottom = g.iter().map(|n| n.staff).max().unwrap();
            if top == bottom
                || g.iter().any(|n| {
                    matches!(
                        m.bar.staves[n.staff].mode,
                        NotationMode::Jianpu | NotationMode::Chant
                    )
                })
            {
                continue;
            }
            let y = (bases[top] + m.bar.staves[top].height() + bases[bottom]) / 2.;
            let mut prev = None;
            for n in g {
                let down = n.staff == top;
                let x = m.at(n.time) + stem_x(!down);
                for h in &n.heads {
                    let a = bases[n.staff] + h.y;
                    self.line(x, a, 0., y - a, font::STEM);
                }
                if let Some((a, v)) = prev {
                    for l in 3..=n.value.min(v) {
                        self.line(a, y + (l - 3) as f32 * 0.75, x - a, 0., font::BEAM);
                    }
                }
                prev = Some((x, n.value));
            }
        }
    }
}
