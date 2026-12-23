use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const ACCIDENTAL_GAP: f32 = 0.51;
pub(super) const LEDGER_EXTENSION: f32 = 0.34;
// From a notehead to its first dot, and from dot to dot.
pub(super) const FIRST_DOT: f32 = 0.7;
pub(super) const DOT_STEP: f32 = 0.91;
pub(super) const ARPEGGIO: f32 = 1.;
pub(super) const ENCLOSURE_GAP: f32 = 0.48;
pub(super) const REST_INSET: f32 = 0.63;
pub(super) const PAUSE_GAP: f32 = 0.56;

pub(super) fn head(value: i8) -> u16 {
    match value {
        -3 => 0xe95c,
        -2 => 0xe95d,
        -1 => 0xe0a0,
        v => 0xe0a2 + v.min(2) as u16,
    }
}

impl Head {
    pub(super) fn shape(&self, usual: u16) -> u16 {
        self.symbol
            .filter(|&s| s != musicxml::NO_HEAD)
            .unwrap_or(usual)
    }
    // Room for brackets around the head and around its accidental.
    fn enclosures(&self, scale: f32) -> (f32, f32) {
        let room = |code| (font::glyph(code).0 + ENCLOSURE_GAP) * scale;
        let head = if self.parentheses { room(0xe26a) } else { 0. };
        (head, self.enclosure.map_or(0., room))
    }
    fn left(&self, half: f32, scale: f32) -> f32 {
        let (head, accidental) = self.enclosures(scale);
        (self.accidental_x - accidental).min(self.dx - half - head)
    }
}

impl Note {
    pub(super) fn scale(&self) -> f32 {
        match (self.grace, self.cue) {
            (true, _) => 0.64,
            (_, true) => 0.72,
            _ => 1.,
        }
    }
    pub(super) fn rest(&self) -> u16 {
        0xe4e0 + (self.value + 3) as u16
    }
    // Grace notes at the same beat occupy separate horizontal slots.
    fn cluster_key(&self) -> (usize, u32, i32) {
        let slot = if self.grace { self.dx as i32 } else { 0 };
        (self.staff, self.time, slot)
    }
    // The heights of its lowest and highest heads.
    fn reach(&self) -> (f32, f32) {
        let ys = self.heads.iter().map(|h| h.y);
        ys.fold((f32::MIN, f32::MAX), |r, y| (r.0.max(y), r.1.min(y)))
    }

    fn stem_up(&self, height: f32) -> bool {
        self.stem.unwrap_or_else(|| {
            let ends = self.heads.first().zip(self.heads.last());
            self.grace || ends.is_some_and(|(a, b)| a.y + b.y > height)
        })
    }
    pub(super) fn left_extent(&self) -> f32 {
        let half = font::glyph(head(self.value)).0 * self.scale() / 2.;
        let extents = self.heads.iter().map(|h| -h.left(half, self.scale()));
        extents.fold(half, f32::max)
    }
    pub(super) fn has_stem(&self) -> bool {
        !self.stemless && self.value > 0 && !self.heads.is_empty()
    }
    // Tremolo strokes across its own stem.
    pub(super) fn strokes(&self) -> u8 {
        if self.tremolo_start.is_some() {
            return 0;
        }
        self.tremolo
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

// Its symbol and dots, and whether its stem points up.
type Look = (u16, usize, bool);

#[derive(Default)]
struct Cluster {
    heads: Vec<(f32, f32, f32, Look)>, // center, height, half width
    left: f32,
    signs: Vec<[f32; 4]>, // ink boxes, rightmost first
}

impl Cluster {
    // Move left only when the new accidental overlaps an earlier one.
    fn accidental(&mut self, code: u16, y: f32, scale: f32, room: f32) -> f32 {
        let [l, t, r, b] = font::glyph(code).2.map(|v| v * scale);
        let (l, r) = (l - room, r + room);
        let (top, bottom) = (y + t, y + b);
        let gap = ACCIDENTAL_GAP * scale;
        let mut x = self.left - 0.36 * scale - r;
        for &[left, above, right, below] in &self.signs {
            if right + gap <= x + l {
                break;
            }
            if above < bottom + 0.193 && below > top - 0.193 {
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
    // Only a new clef or key can follow on the same line.
    pub fn joins(&self, next: &Bar) -> bool {
        self.staves.len() == next.staves.len()
            && self.staves.iter().zip(&next.staves).all(|(a, b)| {
                let fixed = |s: &Staff| (s.lines, s.mode, s.grand, s.strings, s.paired, s.size);
                let tonic = matches!(a.mode, NotationMode::Jianpu | NotationMode::Nashville);
                let moved = tonic && (a.key, a.custom) != (b.key, b.custom);
                a == b || !moved && a.strings == 0 && fixed(a) == fixed(b)
            })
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
        let mut voices = BTreeMap::<usize, BTreeSet<u32>>::new();
        for n in &b.notes {
            voices.entry(n.staff).or_default().insert(n.voice);
        }
        let mut graces = BTreeMap::new();
        for n in b.notes.iter_mut().rev().filter(|n| n.grace) {
            let shift = graces.entry((n.staff, n.voice, n.time)).or_insert(0.);
            *shift -= 1.64;
            n.dx = *shift;
        }
        // The lowest head on an up stem, the highest on a down stem, and the most dots on each.
        let mut sides = BTreeMap::new();
        for n in &mut b.notes {
            let vs = &voices[&n.staff];
            if vs.len() > 1 {
                n.polyphonic = true;
                n.stem.get_or_insert(vs.first() == Some(&n.voice));
            }
            if vs.len() > 1 && !n.grace && b.staves[n.staff].strings == 0 {
                let side = sides.entry((n.staff, n.time));
                let (low, high, dots) = side.or_insert((f32::MIN, f32::MAX, [0; 2]));
                let up = n.stem == Some(true);
                match up {
                    true => *low = low.max(n.reach().0),
                    false => *high = high.min(n.reach().1),
                }
                dots[usize::from(up)] = n.dots.max(dots[usize::from(up)]);
            }
        }
        // A stem never runs through another voice: move one voice aside, and its dots past both.
        for n in b
            .notes
            .iter_mut()
            .filter(|n| !n.grace && !n.heads.is_empty())
        {
            let Some((low, high, dots)) = sides.get(&(n.staff, n.time)) else {
                continue;
            };
            if low > high {
                let width = font::glyph(head(n.value)).0 + font::STEM;
                let right = (n.stem == Some(true)) == (dots[1] >= dots[0]);
                let room = if right { &mut n.dx } else { &mut n.dots_dx };
                *room = width;
            }
        }
        let mut columns = BTreeMap::new();
        let mut frets = BTreeMap::new();
        for n in &mut b.notes {
            let cluster: &mut Cluster = columns.entry(n.cluster_key()).or_default();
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
            let dir = if up { 1. } else { -1. };
            let aside = if n.grace { 0. } else { n.dx };
            for h in &mut n.heads {
                let half = half + h.enclosures(scale).0;
                if let Some(label) = &h.fret {
                    let half = tab::half_width(label);
                    let string = (n.staff, n.time, (h.y / tab::GAP).round() as u8);
                    let right = frets.entry(string).or_insert(f32::NEG_INFINITY);
                    h.dx = (*right + 0.2 + half - n.dx).max(0.);
                    *right = n.dx + h.dx + half;
                    continue;
                }
                let look = (h.shape(head(n.value)), n.dots, up);
                let stemmed = n.value > 0 && !n.grace && h.accidental.is_none();
                // Neighboring heads overlap by the width of a stem, level heads don't.
                while let Some(&(x, y, w, _)) = cluster.heads.iter().find(|&&(x, y, w, other)| {
                    let off = (aside + h.dx - x).abs();
                    // Two voices share a head that looks the same in both.
                    let twin = stemmed && other == (look.0, look.1, !up);
                    (h.y - y).abs() < 1.
                        && off < half + w - (font::STEM + 0.02) * scale
                        && !(twin && h.y == y && w == half && off < 0.01)
                }) {
                    let lap = if h.y == y { -0.1 } else { font::STEM };
                    h.dx = x - aside + dir * (half + w - lap * scale);
                }
                cluster.heads.push((aside + h.dx, h.y, half, look));
                cluster.left = cluster.left.min(aside + h.dx - half);
            }
        }
        // Place accidentals after all voices have placed their heads.
        for n in &mut b.notes {
            let scale = n.scale();
            let cluster = columns.get_mut(&n.cluster_key()).unwrap();
            for h in &mut n.heads {
                let Some(code) = h.accidental else { continue };
                let x = cluster.accidental(code, h.y, scale, h.enclosures(scale).1);
                h.accidental_x = if n.grace { x } else { x - n.dx };
            }
        }
        // Move grace notes clear of the next note's accidentals.
        let mut room = BTreeMap::new();
        for n in b.notes.iter().filter(|n| !n.grace) {
            let r = room.entry((n.staff, n.time)).or_insert(1_f32);
            *r = r.max(n.left_extent());
        }
        for n in b.notes.iter_mut().filter(|n| n.grace) {
            n.dx -= room.get(&(n.staff, n.time)).map_or(0., |r| r - 1.);
        }
        i += 1;
    }
    // Warn of a new clef before the barline.
    for i in 1..bars.len() {
        let (head, tail) = bars.split_at_mut(i);
        let (last, next) = (&mut head[i - 1], &tail[0]);
        for (j, &s) in next.staves.iter().enumerate() {
            let old = last.staff_at(j, last.duration);
            if (old.clef, old.line) != (s.clef, s.line) && last.joins(next) {
                last.clefs.push((j, last.duration, s));
            }
        }
    }
    Ok(())
}

impl Lyric {
    // Room for the word on each side of its middle.
    fn room(&self, size: f32, large: bool) -> (f32, f32) {
        let half = self.half(size, large);
        // A word space keeps two words from reading as one.
        (half, half + if self.hyphen { 0.86 } else { size * 0.25 })
    }
    pub fn half(&self, size: f32, large: bool) -> f32 {
        verse_width(&self.text, size, large) / 2.
    }
}

/// Center each word on its note, or as near as its neighbors allow.
pub fn words(row: &[(f32, &Lyric)], size: f32, large: bool, right: f32) -> Vec<f32> {
    let mut rooms = Vec::from_iter(row.iter().map(|w| w.1.room(size, large)));
    // Two voices may share a word.
    let shared = |i: usize| row[i + 1].0 - row[i].0 < 0.01;
    for i in (1..row.len()).filter(|i| shared(i - 1)) {
        rooms[i] = (
            rooms[i].0.max(rooms[i - 1].0),
            rooms[i].1.max(rooms[i - 1].1),
        );
    }
    let step = |i: usize| {
        if shared(i) {
            0.
        } else {
            rooms[i].1 + rooms[i + 1].0
        }
    };
    let mut last = Vec::from_iter(row.iter().map(|w| w.0 + SLIDE));
    if let Some((end, room)) = last.last_mut().zip(rooms.last()) {
        *end = end.min(right - room.0);
    }
    for i in (1..row.len()).rev() {
        last[i - 1] = last[i - 1].min(last[i] - step(i - 1));
    }
    let mut middles: Vec<f32> = vec![];
    for (i, &(x, _)) in row.iter().enumerate() {
        let from = i.checked_sub(1).map_or(f32::MIN, |k| middles[k] + step(k));
        middles.push(x.min(last[i]).max(from).max(x - SLIDE));
    }
    middles
}

/// The room that augmentation dots take beside a notehead.
pub fn dots(count: usize) -> f32 {
    match count {
        0 => 0.,
        n => FIRST_DOT + (n - 1) as f32 * DOT_STEP + 0.178,
    }
}

/// The size of a clef that changes inside a line.
pub const CLEF_CHANGE: f32 = 0.75;
/// The width of a barline.
pub const BARLINE: f32 = 0.147;
/// From a barline to the time signature.
pub const METER: f32 = 0.5;
// The most that a word may stand off the middle of its note.
const SLIDE: f32 = 1.06;
// From an accidental to the ink before it.
const ACCIDENTAL_ROOM: f32 = 0.197;
// The least step from beat to beat, across all staves.
const STEP: f32 = 1.15;

// Notes at one time, and the gap after them.
struct Column {
    note: f32,
    spring: f32,
    slack: f32, // stretch that the signs in the gap already take up
}

pub struct Spacing {
    pub key: f32,                           // room for a new key inside a line
    pub clefs: BTreeMap<(usize, u32), f32>, // from a new clef to its beat
    x: Vec<(u32, Column)>,
    pub min: f32,
    spring: f32, // stretch for a bar with little rhythm of its own
}

impl Spacing {
    fn gaps(&self) -> impl Iterator<Item = (f32, f32)> {
        let gaps = self.x.iter().map(|(_, c)| (c.spring, c.slack));
        gaps.chain([(self.spring, 0.)])
    }
    // Place the notes of a stretched bar, and find its width.
    pub fn place(&self, tension: f32) -> (BTreeMap<u32, f32>, f32) {
        let mut more = 0.;
        let place = |(t, c): &(u32, Column)| {
            let x = c.note + more;
            more += (c.spring * tension - c.slack).max(0.);
            (*t, x)
        };
        let x = self.x.iter().map(place).collect();
        (x, self.min + more + self.spring * tension)
    }
}

/// The room that bars need inside a line.
pub fn size(line: &[Spacing]) -> f32 {
    line.iter().map(|s| s.min + s.key).sum::<f32>() - line[0].key
}

/// The tension that stretches bars over a room, at most `most`.
pub fn tension(line: &[Spacing], room: f32, most: f32) -> f32 {
    let room = room - size(line);
    let mut tension = most;
    // Each step drops gaps that their signs fill, so this ends.
    loop {
        let open = line.iter().flat_map(Spacing::gaps);
        let open = open.filter(|(spring, slack)| spring * tension > *slack);
        let (spring, slack) = open.fold((0., 0.), |a, b| (a.0 + b.0, a.1 + b.1));
        let next = (room + slack) / spring;
        if room <= 0. || next >= tension {
            return if room > 0. { tension } else { room / spring };
        }
        tension = next;
    }
}

// A row of notes or labels: its staff, kind and verse.
type Row<'a> = (usize, &'a str, usize);

impl Bar {
    // A tight bar has less white beside its notes.
    pub fn spacing(&self, last: &Bar, large: bool, tight: bool) -> Spacing {
        let chart = self.staves[0].chart();
        let (pad, step) = if tight { (0.138, 1.31) } else { (0.18, STEP) };
        let minimum = font::glyph(0xe0a4).0 / 2. + pad;
        // The room that each row needs around each beat.
        let mut rows = BTreeMap::<(u32, Row), (f32, f32)>::new();
        let mut widen = |time, row, left: f32, right: f32| {
            let room: &mut (f32, f32) = rows.entry((time, row)).or_default();
            *room = (room.0.max(left), room.1.max(right));
        };
        let signed = |n: &&Note| n.heads.iter().any(|h| h.accidental.is_some());
        let signed: BTreeSet<_> = self.notes.iter().filter(signed).map(|n| n.staff).collect();
        for n in &self.notes {
            let (mut left, mut right) = (minimum, minimum);
            let (l, r) = (&mut left, &mut right);
            let staff = self.staves[n.staff];
            if staff.mode == NotationMode::Jianpu {
                let half = views::half_width(n, staff) + 0.26;
                *l = l.max(half - n.dx);
                let (dashes, dots) = views::extensions(n);
                *r = r.max(half + dots as f32 * 0.69 + dashes as f32 * 1.6);
            }
            let scale = n.scale();
            let rest = n.heads.is_empty();
            let half = font::glyph(if rest { n.rest() } else { head(n.value) }).0 * scale / 2.;
            if rest {
                let room = half + 0.073;
                *l = l.max(room);
                *r = r.max(room + dots(n.dots));
            }
            for h in &n.heads {
                if let Some(f) = &h.fret {
                    let w = tab::half_width(f) + 0.26;
                    *l = l.max(w - n.dx - h.dx);
                    *r = r.max(w + n.dx + h.dx + h.bends.len() as f32 * tab::BEND);
                }
                let x = n.dx + h.dx;
                let wide = half + h.enclosures(scale).0;
                *r = r.max(pad + wide + x + dots(n.dots));
                if staff.strings > 0 || staff.mode == NotationMode::Jianpu {
                    *l = l.max(pad - n.dx - h.left(half, scale));
                    continue;
                }
                *l = l.max(pad + wide - x);
                // Ledger lines need room only beside others on their side of the staff.
                let ledger = h.y <= -1. || h.y >= staff.height() + 1.;
                let end = half + LEDGER_EXTENSION;
                if ledger {
                    let row = (n.staff, "ledger", usize::from(h.y > 0.));
                    widen(n.time, row, end + 0.071 - x, end + 0.071 + x);
                }
                if !signed.contains(&n.staff) {
                    continue;
                }
                // An accidental needs room only beside ink at its own height.
                let mut ink = |top: f32, bottom: f32, left, right| {
                    let band = |y: f32| (y + 64.).clamp(0., 128.) as usize;
                    for k in band(top)..=band(bottom) {
                        widen(n.time, (n.staff, "ink", k), left, right);
                    }
                };
                ink(h.y - 0.5, h.y + 0.5, 0., wide + x + dots(n.dots));
                if ledger {
                    let edge = if h.y > 0. { staff.height() } else { 0. };
                    ink(h.y.min(edge), h.y.max(edge), 0., end + x);
                }
                if n.has_stem() {
                    let up = n.stem_up(staff.height());
                    let beamed = n.beams[0] != Beam::None;
                    // A beam can be any height above its lowest notes.
                    let length = if beamed { 12. } else { 3.5 };
                    let end = if up { h.y - length } else { h.y + length };
                    let flag = if n.value >= 3 && !beamed { 1. } else { 0. };
                    ink(h.y.min(end), h.y.max(end), 0., x + stem_x(up) + flag);
                }
                if let Some(code) = h.accidental {
                    let [_, top, _, bottom] = font::glyph(code).2.map(|v| h.y + v * scale);
                    let reach = -n.dx - h.left(half, scale);
                    ink(top, bottom, reach + ACCIDENTAL_ROOM, 0.);
                }
            }
            if n.has_stem()
                && n.value >= 3
                && n.beams[0] == Beam::None
                && !n.grace
                && staff.strings == 0
            {
                let up = n.stem_up(staff.height());
                *r = r.max(
                    n.dx + stem_x(up) - font::STEM / 2. + font::glyph(n.flag(up)).2[2] + 0.041,
                );
            }
            if n.strokes() > 0 && staff.strings == 0 {
                let stem = if n.has_stem() {
                    stem_x(n.stem_up(staff.height()))
                } else {
                    0.
                };
                let stem = n.dx + stem;
                *l = l.max(0.8 + pad - stem);
                *r = r.max(0.8 + pad + stem);
            }
            if n.arpeggio.is_some() {
                *l = l.max(n.left_extent() - n.dx + ARPEGGIO + 0.24);
            }
            // Wide marks need clearance on both sides of the beat.
            for &(code, _) in &n.marks {
                let extent = font::glyph(code).0 / 2. + 0.03;
                match code {
                    0xe4ce | 0xe4d1 => *r = r.max(half + PAUSE_GAP + 2. * extent + n.dx),
                    0xe5d0 | 0xe5e0 => *l = l.max(n.left_extent() + 2. * extent - n.dx),
                    0xe5d5 | 0xe5d7 => {
                        *r = r.max(half + 2. * extent + n.dx + dots(n.dots));
                    }
                    _ => {
                        *l = l.max(extent - n.dx);
                        *r = r.max(extent + n.dx);
                    }
                }
            }
            for lyric in &n.lyrics {
                let (l, r) = lyric.room(if large { 1.85 } else { 2.2 }, large);
                widen(n.time, (n.staff, "lyric", lyric.verse), l, r);
            }
            if n.heads.is_empty() && signed.contains(&n.staff) {
                for k in 64..=68 {
                    widen(n.time, (n.staff, "ink", k), 0., *r - pad);
                }
            }
            widen(n.time, (n.staff, "", 0), left, right);
        }
        for m in &self.marks {
            let kinds = ["harmony", "implied", "effect", "figures", "wind", "name"];
            let inside = m.time < self.duration || chart || m.kind == "figures";
            if inside && kinds.contains(&m.kind.as_str()) {
                let size = match (chart, large) {
                    (true, _) => 2.33,
                    (_, true) => 2.42,
                    _ => 1.82,
                };
                let w = m.width(size, large) / 2. + 0.25;
                widen(m.time, (m.staff, &m.kind, 0), w - m.dx, w + m.dx);
            }
        }
        let mut clefs = BTreeMap::new();
        for &(j, t, c) in &self.clefs {
            if !c.hide_clef && self.staves[j].mode != NotationMode::Jianpu {
                // The clef stands clear of everything on its staff at that beat.
                let ink = rows.range((t, (j, "", 0))..(t, (j, "lyric", 0)));
                let near = ink.filter(|r| ["", "ink", "ledger"].contains(&r.0.1.1));
                let left =
                    near.map(|r| r.1.0).fold(0., f32::max) + CLEF_CHANGE * font::glyph(c.clef).0;
                clefs.insert((j, t), left);
                rows.entry((t, (j, "", 0))).or_default().0 = left + pad;
            }
        }
        if chart {
            rows.entry((0, (0, "", 0))).or_default();
        }
        let start = 0.31 + self.opening();
        let step = if chart { 0. } else { step };
        let mut x: Vec<(u32, Column)> = vec![];
        let mut edges = BTreeMap::new();
        for (&(t, row), &(left, right)) in &rows {
            if x.last().is_none_or(|c| c.0 < t) {
                let note = x.last().map_or(start, |c| c.1.note + step);
                x.push((
                    t,
                    Column {
                        note,
                        spring: 0.,
                        slack: 0.,
                    },
                ));
            }
            // Only a chart sets its labels beside the opening signs.
            let open = if chart || ["", "ink", "ledger"].contains(&row.1) {
                start
            } else {
                0.
            };
            // Rows need room only for themselves. Share it among the columns they pass.
            let (from, edge) = edges
                .get(&row)
                .map_or((0, open), |&(i, right): &(usize, f32)| {
                    (i, x[i - 1].1.note + right)
                });
            let slide = if row.1 == "lyric" { SLIDE } else { 0. };
            let lack = edge + left - slide - x[x.len() - 1].1.note;
            let share = lack.max(0.) / (x.len() - from).max(1) as f32;
            for ((_, col), k) in x[from..].iter_mut().zip(1..) {
                col.note += share * k as f32;
            }
            let off = (edge + left - x[x.len() - 1].1.note).max(-slide);
            edges.insert(row, (x.len(), right + off));
        }
        let edge = x.last().map_or(start, |c| c.1.note + step);
        let edge = edges
            .iter()
            .map(|(row, &(i, right))| {
                // A flag keeps as far from the barline as from a head.
                let line = if row.1.is_empty() { BARLINE + pad } else { 0. };
                x[i - 1].1.note + right + line
            })
            .fold(edge, f32::max);
        // Leave room for a sign that fills the bar.
        let min = edge.max(self.opening() + self.sign(pad));
        // Signs use the stretch of their gap before they widen it.
        let (mut end, mut spring) = ((self.duration, min), 0.);
        for (t, col) in x.iter_mut().rev() {
            let beats = end.0.saturating_sub(*t) as f32 / TICKS_PER_QUARTER as f32;
            col.spring = if chart {
                beats * 0.34
            } else {
                (2.35 + 0.93 * beats.max(0.0625).log2()).clamp(0.139, 4.21)
            };
            col.slack = (end.1 - col.note - step).max(0.);
            spring += col.spring;
            end = (*t, col.note);
        }
        let staves = last.staves.iter().zip(&self.staves);
        let keys = staves.map(|(a, b)| a.new_key(*b, |_, _, _| {}));
        Spacing {
            key: keys.fold(0., f32::max),
            clefs,
            x,
            min: (min + self.closing()).max(2.09),
            spring: (0.51 - spring).max(0.),
        }
    }
    // The least room between the opening and closing signs for one that stands for whole bars.
    fn sign(&self, pad: f32) -> f32 {
        let widths = self.styles.iter().map(|s| match s.0 {
            0 => 0.,
            1 => font::glyph(0xe500).0 + 2. * pad,
            // Two bars share the sign on their barline.
            _ => font::glyph(0xe501).0 / 2. + pad,
        });
        // A multimeasure rest is at least twice as long as it is tall.
        let rest = if self.rests > 1 {
            4. + 2. * REST_INSET
        } else {
            0.
        };
        widths.fold(rest, f32::max)
    }
    pub fn opening(&self) -> f32 {
        if self.repeat {
            self.repeat_x() + 1.82
        } else {
            self.meter_width()
        }
    }
    pub fn closing(&self) -> f32 {
        match self.end.as_str() {
            "repeat" => 1.32,
            double if double.contains('-') => 0.52,
            _ => 0.033,
        }
    }
    // The time signature stands as far from an opening repeat as from the line before it.
    pub fn repeat_x(&self) -> f32 {
        self.after_meter(2. * METER)
    }
    pub fn meter_width(&self) -> f32 {
        self.after_meter(0.37)
    }
    fn after_meter(&self, room: f32) -> f32 {
        let widths = self.meters.iter().map(|m| m.1.place(|_, _, _| {}) + room);
        widths.fold(0., f32::max)
    }
    pub fn prefix(&self) -> f32 {
        let widths = self.staves.iter().map(|s| s.prefix(|_, _, _| {}));
        widths.fold(0., f32::max)
    }
}

pub fn wrap(s: &str, size: f32, room: f32, large: bool) -> Vec<String> {
    let mut lines = vec![];
    for paragraph in s.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            if !line.is_empty()
                && text_width(&line, size, large) + text_width(word, size, large) + size * 0.4
                    > room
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

// Bold Times is wider than regular Times, and large print's bold sans is wider still.
pub const BOLD: f32 = 1.07;
/// The width of text in Times, with room for bold.
pub fn text_width(s: &str, size: f32, large: bool) -> f32 {
    let em = |c| match c {
        '\u{1}'..='\u{4}' => 0.,
        '|' | '\'' => 0.19,
        '¹' | '²' | '³' | '⁴'..='⁹' => 0.31,
        ' ' | '\u{a0}' | '.' | ',' => 0.25,
        'i' | 'j' | 'l' | 't' | '/' | '\\' | ':' | ';' | 'ì'..='ï' => 0.28,
        '-' | '!' | '`' | '(' | ')' | '[' | ']' | 'I' | 'f' | 'r' | '‘' | '’' => 0.33,
        'J' | 's' => 0.39,
        '?' | 'a' | 'c' | 'e' | 'z' | '"' | '“' | '”' | 'à'..='å' | 'ç'..='ë' => 0.44,
        '+' | '<' | '=' | '>' | 'F' | 'P' | 'S' => 0.56,
        'B' | 'C' | 'E' | 'L' | 'R' | 'T' | 'Z' => 0.65,
        '&' | 'm' => 0.78,
        '%' | '@' | 'M' | 'W' | '—' | '…' => 0.92,
        'A'..='Z' | 'w' => 0.72,
        '!'..='~' | '–' | '«' | '»' | 'ß'..='ɏ' => 0.5,
        c if c > '\u{2fff}' => 1.,
        _ => 0.72,
    };
    size * s.chars().map(em).sum::<f32>() * if large { 1.19 } else { BOLD }
}

/// The width of a sung word, which only large print sets bold.
pub fn verse_width(s: &str, size: f32, large: bool) -> f32 {
    text_width(s, size, large) / if large { 1. } else { BOLD }
}

// Minimize changes in spring tension. A short final line may stay ragged.
pub fn breaks(
    bars: &[Bar],
    spacing: &[Spacing],
    tight: &[Spacing],
    room: f32,
    indent: f32,
    file: bool,
) -> Vec<usize> {
    let n = bars.len();
    let mut next = vec![0; n];
    let mut cost = vec![0.; n + 1];
    for i in (0..n).rev() {
        let width = room - bars[i].prefix() - if i == 0 { indent } else { 0. };
        let mut stretch = [f32::MAX; 2];
        cost[i] = f32::INFINITY;
        for j in i..n {
            let breaks = j > i && !bars[j - 1].joins(&bars[j]) || file && bars[j].new_line;
            // Tight bars are better than another line.
            let close = size(&spacing[i..=j]) > width;
            if j > i && (breaks || close && size(&tight[i..=j]) > width) {
                break;
            }
            let line = if close { tight } else { spacing };
            let stretch = &mut stretch[usize::from(close)];
            *stretch = tension(&line[i..=j], width, *stretch);
            let tension = *stretch - 0.95;
            let bad = if j + 1 == n && tension > 0. {
                if i == j && i > 0 { 1.89 } else { 0. }
            } else {
                tension * if tension < 0. { 3.94 } else { 1. }
            };
            // Every line takes paper. The file's own lines split only where they must.
            let line = if file { 1e3 } else { 3.82 };
            let end = if bars[j].end.is_empty() { 3.87 } else { 0. };
            let score = cost[j + 1] + line + bad.abs().powi(3) + end;
            if score < cost[i] {
                next[i] = j + 1;
                cost[i] = score;
            }
        }
    }
    next
}
