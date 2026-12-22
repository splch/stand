use super::*;
use std::collections::BTreeMap;

pub(super) const ACCIDENTAL_GAP: f32 = 0.24;
pub(super) const LEDGER_EXTENSION: f32 = 0.25;

pub(super) fn head(value: i8) -> u16 {
    match value {
        -3 => 0xe95c,
        -2 => 0xe95d,
        -1 => 0xe0a0,
        v => 0xe0a2 + v.min(2) as u16,
    }
}

impl Note {
    pub(super) fn scale(&self) -> f32 {
        if self.grace { 0.65 } else { 1. }
    }
    pub(super) fn rest(&self) -> u16 {
        0xe4e0 + (self.value + 3) as u16
    }
    // Grace notes at the same beat occupy separate horizontal slots.
    fn cluster_key(&self) -> (usize, u32, i32) {
        (self.staff, self.time, self.dx as i32)
    }

    fn stem_up(&self, height: f32) -> bool {
        self.stem.unwrap_or_else(|| {
            self.heads
                .first()
                .zip(self.heads.last())
                .is_some_and(|(a, b)| a.y + b.y > height)
        })
    }
    pub(super) fn left_extent(&self) -> f32 {
        let half = font::glyph(head(self.value)).0 * self.scale() / 2.;
        self.heads
            .iter()
            .map(|h| (-h.accidental_x).max(half - h.dx))
            .fold(half, f32::max)
    }
    pub(super) fn has_stem(&self) -> bool {
        !self.stemless && self.value > 0 && !self.heads.is_empty()
    }
    pub(super) fn flag(&self, up: bool) -> u16 {
        0xe240 + 2 * (self.value - 3) as u16 + u16::from(!up)
    }
}

// The stem straddles the join between two displaced heads a second apart.
pub(super) fn stem_x(up: bool) -> f32 {
    let offset = (font::glyph(0xe0a4).0 - font::STEM) / 2.;
    if up { offset } else { -offset }
}

#[derive(Default)]
struct Cluster {
    heads: Vec<(f32, f32)>,
    left: f32,
    signs: Vec<[f32; 4]>, // ink boxes, rightmost first
}

impl Cluster {
    // Move left only when the new accidental overlaps an earlier one.
    fn accidental(&mut self, code: u16, y: f32, scale: f32) -> f32 {
        let [l, t, r, b] = font::glyph(code).2.map(|v| v * scale);
        let (top, bottom) = (y + t, y + b);
        let gap = ACCIDENTAL_GAP * scale;
        let mut x = self.left - 0.34 * scale - r;
        for &[left, above, right, below] in &self.signs {
            if right + gap <= x + l {
                break;
            }
            if above < bottom + 0.2 && below > top - 0.2 {
                x = x.min(left - gap - r);
            }
        }
        let i = self.signs.partition_point(|s| s[2] > x + r);
        self.signs.insert(i, [x + l, top, x + r, bottom]);
        x
    }
}

impl Bar {
    fn is_rest(&self) -> bool {
        self.clefs.is_empty() && self.notes.iter().all(|n| n.heads.is_empty())
    }
    fn continues(&self, last: &Bar) -> bool {
        matches!(last.end.as_str(), "" | "regular")
            && !last.stop_ending
            && !self.repeat
            && self.ending.is_empty()
            && self.meters.is_empty()
            && self.marks.is_empty()
            && self.staves == last.staves
    }
}

// Chords and voices share accidental columns. Reserve space before breaking lines.
pub fn prepare(bars: &mut Vec<Bar>) -> Result<(), String> {
    let mut i = 0;
    while i < bars.len() {
        let count = bars[i].rests;
        let group = bars.get(i..i.saturating_add(count)).unwrap_or_default();
        // Merge only bars with nothing to draw between them.
        if group.len() > 1
            && group.iter().all(Bar::is_rest)
            && group.windows(2).all(|w| w[1].continues(&w[0]))
        {
            let rest: Vec<_> = bars.drain(i + 1..i + count).collect();
            let b = &mut bars[i];
            b.notes.clear();
            for other in rest {
                b.ids.extend(other.ids);
                b.end = other.end;
                b.stop_ending = other.stop_ending;
            }
        } else {
            bars[i].rests = 0;
        }
        let b = &mut bars[i];
        // Bound collision searches on malformed measures.
        if b.notes.len() > 8192 || b.marks.len() > 2048 {
            return Err("measure too large".into());
        }
        let mut voices = BTreeMap::new();
        for n in &b.notes {
            voices
                .entry(n.staff)
                .or_insert_with(std::collections::BTreeSet::new)
                .insert(n.voice);
        }
        let mut graces = BTreeMap::new();
        for n in b.notes.iter_mut().rev().filter(|n| n.grace) {
            let shift = graces.entry((n.staff, n.voice, n.time)).or_insert(0.);
            *shift -= 2.;
            n.dx = *shift;
        }
        let mut columns = BTreeMap::new();
        let mut frets = BTreeMap::new();
        for n in &mut b.notes {
            let vs = &voices[&n.staff];
            if vs.len() > 1 {
                n.polyphonic = true;
                n.stem.get_or_insert(vs.first() == Some(&n.voice));
            }
            let cluster = columns
                .entry(n.cluster_key())
                .or_insert_with(Cluster::default);
            if cluster.heads.len() + n.heads.len() > 64 {
                return Err("too many simultaneous notes".into());
            }
            n.heads.sort_by(|a, b| b.y.total_cmp(&a.y));
            let up = n.stem_up(b.staves[n.staff].height());
            if !up {
                n.heads.reverse();
            }
            let scale = n.scale();
            let half = font::glyph(head(n.value)).0 * scale / 2.;
            let step = (stem_x(true) - stem_x(false)) * scale;
            for h in &mut n.heads {
                if let Some(label) = &h.fret {
                    let half = tab::half_width(label);
                    let right = frets
                        .entry((n.staff, n.time, (h.y / tab::GAP).round() as u8))
                        .or_insert(f32::NEG_INFINITY);
                    h.dx = (*right + 0.2 + half - n.dx).max(0.);
                    *right = n.dx + h.dx + half;
                    continue;
                }
                while cluster
                    .heads
                    .iter()
                    .any(|&(u, y)| (h.y - y).abs() < 1. && (h.dx - u).abs() < scale)
                {
                    h.dx += if up { step } else { -step };
                }
                cluster.heads.push((h.dx, h.y));
                cluster.left = cluster.left.min(h.dx - half);
            }
        }
        // Place accidentals after all voices have placed their heads.
        for n in &mut b.notes {
            let scale = n.scale();
            let cluster = columns.get_mut(&n.cluster_key()).unwrap();
            for h in &mut n.heads {
                let Some(code) = h.accidental else { continue };
                h.accidental_x = cluster.accidental(code, h.y, scale);
            }
        }
        i += 1;
    }
    Ok(())
}

// Notes and clefs share the same rhythmic stretch.
pub struct Column {
    pub note: f32,
    pub clef: f32,
    pub spring: f32,
}

pub struct Spacing {
    pub x: BTreeMap<u32, Column>,
    pub min: f32,
    pub spring: f32,
}
impl Bar {
    pub fn spacing(&self, large: bool) -> Spacing {
        let chart = self.staves[0].chart();
        let pad = if large { 0.32 } else { 0.24 };
        let minimum = font::glyph(0xe0a4).0 / 2. + pad;
        let mut cols = BTreeMap::new();
        for n in &self.notes {
            let (l, r, _) = cols.entry(n.time).or_insert((minimum, minimum, 0.));
            let staff = self.staves[n.staff];
            if staff.mode == NotationMode::Jianpu {
                *l = l.max(1.8 - n.dx);
                let (dashes, dots) = views::extensions(n);
                *r = r.max(1.8 + dots as f32 * 0.55 + dashes as f32 * 1.6);
            }
            let scale = n.scale();
            let rest = n.heads.is_empty();
            let half = font::glyph(if rest { n.rest() } else { head(n.value) }).0 * scale / 2.;
            if rest {
                let room = half + if n.polyphonic { 1. } else { 0.3 };
                *l = l.max(room);
                *r = r.max(room + n.dots as f32 * 0.55);
            }
            for h in &n.heads {
                if let Some(f) = &h.fret {
                    let w = tab::half_width(f) + 0.25;
                    *l = l.max(w - n.dx - h.dx);
                    *r = r.max(w + n.dx + h.dx);
                }
                let margin = if h.y <= -1. || h.y >= staff.height() + 1. {
                    LEDGER_EXTENSION + 0.08
                } else {
                    pad
                };
                *l = l.max(margin - n.dx - h.accidental_x.min(h.dx - half));
                *r = r.max(margin + half + n.dx + h.dx + n.dots as f32 * 0.55);
            }
            if n.has_stem()
                && n.value >= 3
                && n.beams[0] == Beam::None
                && !n.grace
                && staff.strings == 0
            {
                let up = n.stem_up(staff.height());
                *r = r.max(stem_x(up) - font::STEM / 2. + font::glyph(n.flag(up)).2[2] + 0.32);
            }
            if n.arpeggio.is_some() {
                *l = l.max(n.left_extent() - n.dx + 1.35);
            }
            // Wide marks need clearance on both sides of the beat.
            for &code in &n.marks {
                let extent = font::glyph(code).0 / 2. + 0.12;
                *l = l.max(extent - n.dx);
                *r = r.max(extent + n.dx);
            }
            for (_, s, _) in &n.lyrics {
                let w = text_width(s, if large { 1.85 } else { 1.55 }) / 2. + 0.25;
                *l = l.max(w);
                *r = r.max(w);
            }
        }
        for m in &self.marks {
            if matches!(
                m.kind.as_str(),
                "harmony" | "implied" | "effect" | "figures" | "wind" | "name"
            ) && (m.time < self.duration || chart || m.kind == "figures")
            {
                let size = match (chart, large) {
                    (true, _) => 2.2,
                    (_, true) => 2.,
                    _ => 1.8,
                };
                let w = m.width(size) / 2. + 0.3;
                let c = cols.entry(m.time).or_default();
                c.0 = c.0.max(w - m.dx);
                c.1 = c.1.max(w + m.dx);
            }
        }
        for &(_, t, c) in &self.clefs {
            if c.hide_clef {
                continue;
            }
            cols.entry(t).or_default().2 = 3.;
        }
        let mut min = 0.5 + self.meter_width() + if self.repeat { 2. } else { 0. };
        if chart {
            cols.entry(0).or_default();
        }
        let mut spring = 0.;
        let mut x = BTreeMap::new();
        let mut times = cols.keys().copied().skip(1).chain([self.duration]);
        for (&t, &(l, r, clef_width)) in &cols {
            let clef = min;
            min += l + clef_width;
            let note = min;
            x.insert(t, Column { note, clef, spring });
            min += r + if large { 0.5 } else { 0. };
            let beats = times.next().unwrap().saturating_sub(t) as f32 / TICKS_PER_QUARTER as f32;
            spring += if chart {
                beats * 2.
            } else {
                (1.9 + 0.55 * beats.max(0.0625).log2()).clamp(0.45, 4.)
            };
        }
        min += if self.end == "repeat" { 1.8 } else { 0.4 };
        Spacing {
            x,
            min: min.max(3.8),
            spring: spring.max(1.8),
        }
    }
    pub fn meter_width(&self) -> f32 {
        self.meters
            .iter()
            .map(|(_, m)| m.place(|_, _, _| {}) + 0.94)
            .fold(0., f32::max)
    }
    pub fn prefix(&self) -> f32 {
        self.staves
            .iter()
            .map(|s| s.prefix(|_, _, _| {}))
            .fold(0., f32::max)
    }
}

pub fn wrap(s: &str, size: f32, room: f32) -> Vec<String> {
    let mut lines = vec![];
    for paragraph in s.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty()
                && text_width(&line, size) + text_width(word, size) + size * 0.4 > room
            {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

pub fn text_width(s: &str, size: f32) -> f32 {
    size * s
        .chars()
        .map(|c| match c {
            'i' | 'l' | ' ' | '.' | ',' | '-' | '\'' => 0.37,
            'm' | 'w' | 'M' | 'W' => 1.,
            _ if c as u32 > 0x2fff => 1.,
            _ => 0.68,
        })
        .sum::<f32>()
}

// Minimize changes in spring tension. A short final line may stay ragged.
pub fn breaks(bars: &[Bar], spacing: &[Spacing], room: f32, indent: f32) -> Vec<usize> {
    let n = bars.len();
    let mut next = vec![0; n];
    let mut cost = vec![0.; n + 1];
    for i in (0..n).rev() {
        let width = room - bars[i].prefix() - if i == 0 { indent } else { 0. };
        let (mut min, mut spring) = (0., 0.);
        cost[i] = f32::INFINITY;
        for j in i..n {
            min += spacing[j].min;
            spring += spacing[j].spring;
            if j > i && (min > width || bars[i].staves != bars[j].staves) {
                break;
            }
            let tension = (width - min) / spring - 1.;
            let bad = if j + 1 == n && tension > 0. {
                if i == j && i > 0 { 0.7 } else { 0. }
            } else {
                tension * if tension < 0. { 2. } else { 1. }
            };
            let score =
                cost[j + 1] + bad.abs().powi(3) + if bars[j].end.is_empty() { 0.12 } else { 0. };
            if score < cost[i] {
                next[i] = j + 1;
                cost[i] = score;
            }
        }
    }
    next
}
