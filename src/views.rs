use super::*;
use std::{borrow::Cow, collections::BTreeSet};

/// How to draw a score. Charts show the chord symbols in the MusicXML.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum NotationMode {
    #[default]
    Standard,
    ChordChart,
    Nashville,
    ShapeFour,
    ShapeSeven,
    Jianpu,
    Chant,
    Mensural,
}

/// A fingering guide based on written pitches.
#[derive(Clone, Copy)]
pub enum Wind {
    HarmonicaC,
    WhistleD,
    RecorderC,
}

/// Notation and reading aids for one layout.
#[derive(Clone, Copy, Default)]
pub struct LayoutOptions {
    pub mode: NotationMode,
    /// Zero-based voice per pitched staff, in order of first appearance.
    pub jianpu_voice: usize,
    /// Draw 12 pixels per staff space instead of 8, reflowed to fit the page.
    pub large_print: bool,
    /// Color noteheads by letter name.
    pub colors: bool,
    /// Print pitch names below each pitched staff.
    pub names: bool,
    pub wind: Option<Wind>,
    /// Keep the file's line and page breaks, splitting only lines that don't fit.
    pub breaks: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Pitch {
    pub step: usize,
    pub octave: i8,
    pub alter: i8,
}

pub(super) fn pitch_name(step: usize, alter: i8) -> String {
    format!("{}{}", b"CDEFGAB"[step] as char, accidental_text(alter))
}

impl Pitch {
    // Diatonic steps from C0.
    pub(super) fn position(self) -> i16 {
        i16::from(self.octave) * 7 + self.step as i16
    }

    fn wind(self, instrument: Wind) -> Option<String> {
        let midi = (self.octave as i16 + 1) * 12
            + [0, 2, 4, 5, 7, 9, 11][self.step]
            + i16::from((self.alter % 2 == 0).then_some(self.alter / 2)?);
        let (base, holes, masks) = match instrument {
            Wind::HarmonicaC => {
                // One label per semitone from middle C. Empty entries need techniques we don't show.
                let labels = [
                    "+1", "-1'", "-1", "", "+2", "-2''", "-2'", "+3", "-3'''", "-3''", "-3'", "-3",
                    "+4", "-4'", "-4", "", "+5", "-5", "", "+6", "-6'", "-6", "", "-7", "+7", "",
                    "-8", "", "+8", "-9", "", "+9", "", "-10", "", "", "+10",
                ];
                let label = *labels.get(usize::try_from(midi - 60).ok()?)?;
                return (!label.is_empty()).then(|| label.to_owned());
            }
            // One mask per scale degree. The high bit is the top hole or thumb.
            Wind::WhistleD => (
                74,
                6,
                [
                    0b111111, 0b111110, 0b111100, 0b111000, 0b110000, 0b100000, 0, 0b011111,
                ],
            ),
            Wind::RecorderC => (
                72,
                8,
                [
                    0b11111111, 0b11111110, 0b11111100, 0b11111011, 0b11110000, 0b11100000,
                    0b11000000, 0b10100000,
                ],
            ),
        };
        let degree = [0, 2, 4, 5, 7, 9, 11, 12]
            .iter()
            .position(|&v| v == midi - base)?;
        let mask = format!("{:0holes$b}", masks[degree]);
        Some(mask.replace('0', "○").replace('1', "●"))
    }
}

pub(super) fn shape(name: &str, value: i8) -> Option<u16> {
    let i = ["so", "la", "fa", "fa up", "mi", "do", "re", "ti"]
        .iter()
        .position(|&v| v == name)?;
    Some(0xe1b0 + 2 * i as u16 + u16::from(value >= 2))
}

impl Staff {
    fn pitched(self) -> bool {
        self.strings == 0 && self.clef != 0xe069
    }

    pub fn chart(self) -> bool {
        matches!(
            self.mode,
            NotationMode::ChordChart | NotationMode::Nashville
        )
    }
    pub fn alter(self, step: usize) -> i8 {
        let order = if self.key < 0 {
            [6, 2, 5, 1, 4, 0, 3]
        } else {
            [3, 0, 4, 1, 5, 2, 6]
        };
        self.custom[step].unwrap_or_else(|| {
            if order[..self.key.unsigned_abs() as usize].contains(&step) {
                self.key.signum() * 2
            } else {
                0
            }
        })
    }
    pub fn tonic(self) -> usize {
        (4 * i16::from(self.key)).rem_euclid(7) as usize
    }
    pub fn degree(self, step: usize, alter: i8, nashville: bool) -> String {
        let mut degree = (step + 7 - self.tonic()) % 7;
        let mut delta = alter - self.alter(step);
        if nashville && self.minor {
            degree = (degree + 2) % 7;
            if matches!(degree, 2 | 5 | 6) {
                delta -= 2;
            }
        }
        format!("{}{}", accidental_text(delta), degree + 1)
    }
}

pub(super) fn accidental_text(a: i8) -> &'static str {
    let names = ["𝄫", "♭↓", "♭", "↓", "", "↑", "♯", "♯↑", "𝄪"];
    names.get((a + 4) as usize).unwrap_or(&"?")
}

// One color for each letter from C to B.
const LETTERS: [u32; 7] = [
    0xcb2727, 0xd96000, 0xac8400, 0x348641, 0x087c92, 0x454dba, 0x912884,
];

// From the middle of a stack of digits to the edge of its widest.
pub(super) fn half_width(n: &Note, s: Staff) -> f32 {
    let pitches = n.heads.iter().filter_map(|h| h.pitch);
    pitches
        .map(|p| spacing::text_width(&s.degree(p.step, p.alter, false), 2., false) / 2.)
        .fold(0.46, f32::max)
}

// Show complete extra beats as dashes, and fractional beats as dots.
pub(super) fn extensions(n: &Note) -> (usize, usize) {
    let power = (2 - n.value).max(0) as usize;
    let beats = 1 << power;
    let dashes = 2 * beats - (beats >> n.dots.min(power)) - 1;
    (dashes, n.dots.saturating_sub(power))
}

impl Page {
    pub(super) fn digits(&mut self, n: &Note, x: f32, s: Staff, carry: &mut layout::Carry) {
        let (mut y, edge) = (2., half_width(n, s));
        if n.heads.is_empty() {
            let (text, id) = ("0".into(), n.id.clone());
            self.put(x, y, Shape::Digit { text, id });
        }
        for h in &n.heads {
            let Some(p) = h.pitch else { continue };
            let octave = i16::from(p.octave) - 4 - i16::from(p.step < s.tonic());
            let (text, id) = (s.degree(p.step, p.alter, false), h.id.clone());
            self.put(x, y, Shape::Digit { text, id });
            for k in 0..octave.unsigned_abs() {
                let offset = 1.59 + f32::from(k) * 0.93;
                let lines = f32::from((n.value - 2).max(0)) * 0.52;
                let up = octave > 0;
                let y = if up { y - offset } else { y + offset + lines };
                self.put(x, y, Shape::Dot);
            }
            let top = y - 1.14 - f32::from(octave.max(0)) * 0.93;
            if let Some(tie) = h.tie.1
                && let Some((start, from, rise)) = carry.close(tie, x, top)
            {
                self.arc(start, from, x, top, rise);
            }
            if let Some(tie) = h.tie.0 {
                carry.open(tie, x, top, -0.9);
            }
            y -= 2.92 + f32::from(octave.unsigned_abs()) * 0.93;
        }
        for k in 0..(n.value - 2).max(0) {
            self.line(x - 0.7, 3.35 + f32::from(k) * 0.52, 1.4, 0., 0.13);
        }
        let (dashes, dots) = extensions(n);
        for k in 0..dots {
            self.put(x + edge + 0.8 + k as f32 * 0.69, 2., Shape::Dot);
        }
        for k in 0..dashes {
            let x = x + edge + 0.62 + k as f32 * 1.6 + dots as f32 * 0.69;
            self.line(x, 2., 1., 0., 0.13);
        }
    }
}

impl Score {
    /// Like [`Score::layout`], with a choice of notation and reading aids.
    pub fn layout_with(&self, width: f32, height: f32, options: &LayoutOptions) -> Vec<Page> {
        self.view(options).pages(width, height, None, options)
    }
    /// Like [`Score::excerpt`], with a choice of notation and reading aids.
    pub fn excerpt_with(&self, width: f32, bars_per_line: usize, options: &LayoutOptions) -> Page {
        let limit = Some(bars_per_line.max(1));
        let mut pages = self.view(options).pages(width, f32::MAX, limit, options);
        let mut p = pages.remove(0);
        p.height = p.systems.last().unwrap().1 + 0.6;
        p
    }

    fn view(&self, opt: &LayoutOptions) -> Cow<'_, Self> {
        use NotationMode::*;
        if opt.mode == Standard && !opt.names && !opt.colors && opt.wind.is_none() {
            return Cow::Borrowed(self);
        }
        let mut score = self.clone();
        if matches!(opt.mode, ChordChart | Nashville) {
            score.frames.clear();
            score.groups.clear();
            score.names = vec![String::new()];
            score.short = score.names.clone();
            score.bars.iter_mut().for_each(|b| b.chart(opt.mode));
            return Cow::Owned(score);
        }
        if opt.mode == Jianpu {
            let mut voices = vec![Vec::new(); score.names.len()];
            for b in &mut score.bars {
                b.notes.retain_mut(|n| {
                    if !b.staves[n.staff].pitched() {
                        return true;
                    }
                    let ids = &mut voices[n.staff];
                    if ids.len() <= opt.jianpu_voice && !ids.contains(&n.voice) {
                        ids.push(n.voice);
                    }
                    n.dx *= 1.5; // Two digits with accidentals fit side by side.
                    ids.get(opt.jianpu_voice) == Some(&n.voice)
                });
            }
            // Drop ties that end in a hidden voice.
            let heads = score.bars.iter().flat_map(|b| &b.notes);
            let heads = heads.flat_map(|n| &n.heads);
            let ends: BTreeSet<_> = heads.filter_map(|h| h.tie.1).collect();
            let notes = score.bars.iter_mut().flat_map(|b| &mut b.notes);
            for h in notes.flat_map(|n| &mut n.heads) {
                h.tie.0 = h.tie.0.filter(|tie| ends.contains(tie));
            }
        }
        score.bars.iter_mut().for_each(|b| b.apply_view(opt));
        Cow::Owned(score)
    }
}

impl Bar {
    // Keep the first staff, the chord symbols and the labels.
    fn chart(&mut self, mode: NotationMode) {
        self.notes.clear();
        self.clefs.clear();
        let mut seen = BTreeSet::new();
        self.marks.retain_mut(|m| {
            m.staff = 0;
            if m.kind == "line" && !matches!(m.text.as_str(), "" | "stop") {
                m.kind = "words".into();
            }
            if mode == NotationMode::Nashville
                && let Some(text) = m.nashville.take()
            {
                m.text = text;
            }
            let kinds = ["harmony", "implied", "rehearsal", "words", "segno", "coda"];
            kinds.contains(&m.kind.as_str())
                && seen.insert((m.time, m.kind.clone(), m.text.clone()))
        });
        self.marks.sort_by_key(|m| m.time);
        self.meters.retain(|(staff, _)| *staff == 0);
        self.styles = vec![(0, false)];
        self.staves.truncate(1);
        let s = &mut self.staves[0];
        (s.strings, s.lines, s.mode) = (0, 5, mode);
    }

    fn apply_view(&mut self, opt: &LayoutOptions) {
        use NotationMode::*;
        let mut notes = std::mem::take(&mut self.notes);
        for n in &mut notes {
            let s = self.staff_at(n.staff, n.time);
            if !s.pitched() {
                continue;
            }
            if opt.mode == Jianpu {
                n.heads.sort_by(|a, b| b.y.total_cmp(&a.y));
            }
            for h in &mut n.heads {
                let Some(p) = h.pitch else { continue };
                match opt.mode {
                    ShapeFour | ShapeSeven if h.symbol.is_none() => {
                        let names = if opt.mode == ShapeFour {
                            ["fa", "so", "la", "fa", "so", "la", "mi"]
                        } else {
                            ["do", "re", "mi", "fa", "so", "la", "ti"]
                        };
                        h.symbol = shape(names[(p.step + 7 - s.tonic()) % 7], n.value);
                    }
                    Chant => {
                        h.symbol = Some(0xe990);
                        h.y += f32::from(4 - s.line.min(4)) - s.clef_y();
                    }
                    Mensural => h.symbol = Some(if n.value < 2 { 0xe93c } else { 0xe93d }),
                    _ => {}
                }
                if opt.colors {
                    h.color = Some(LETTERS[p.step]);
                }
                let mut add = |kind, text: &str| {
                    self.mark(n.staff, n.time, kind, text, true);
                    self.marks.last_mut().unwrap().dx = n.dx;
                };
                if opt.names {
                    add("name", &pitch_name(p.step, p.alter));
                }
                if let Some(label) = opt.wind.and_then(|w| p.wind(w)) {
                    add("wind", &label);
                }
            }
        }
        self.notes = notes;
        let changes = self.clefs.iter_mut().map(|c| &mut c.2);
        let staves = self.staves.iter_mut().chain(changes);
        for s in staves.filter(|s| s.pitched()) {
            s.mode = opt.mode;
            if opt.mode == Jianpu {
                s.grand = false;
                s.size = 1.;
            }
            if opt.mode == Chant {
                s.lines = 4;
                s.line = s.line.min(4);
                s.clef = match s.clef {
                    0xe05c => 0xe906,
                    0xe062 => 0xe902,
                    clef => clef,
                };
            }
        }
        if opt.mode == Chant {
            self.meters.clear();
            if self.end.is_empty() {
                self.end = "none".into();
            }
        }
    }
}
