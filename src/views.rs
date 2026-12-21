use super::*;
use std::{borrow::Cow, collections::BTreeSet};

/// How to render a score. Charts use the harmony symbols in the MusicXML.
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

/// Select a notation and optional reading aids for one layout.
#[derive(Clone, Copy, Default)]
pub struct LayoutOptions {
    pub mode: NotationMode,
    /// Zero-based voice per pitched staff, in order of first appearance.
    pub jianpu_voice: usize,
    /// Use 12 pixels per staff space instead of 8 and reflow to fit the page.
    pub large_print: bool,
    /// Color pitched noteheads by letter name.
    pub colors: bool,
    /// Print pitch names below each pitched staff.
    pub names: bool,
    pub wind: Option<Wind>,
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
        if self.alter % 2 != 0 {
            return None;
        }
        let midi = (self.octave as i16 + 1) * 12
            + [0, 2, 4, 5, 7, 9, 11][self.step]
            + i16::from(self.alter / 2);
        let (base, holes, masks) = match instrument {
            Wind::HarmonicaC => {
                // One label per semitone from middle C. Empty entries need overblows or bends we don't show.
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
        let mask: usize = masks[degree];
        Some(
            (0..holes)
                .rev()
                .map(|i| ['○', '●'][(mask >> i) & 1])
                .collect(),
        )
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
        let sign = accidental_text(delta);
        format!("{sign}{}", degree + 1)
    }
}

fn accidental_text(a: i8) -> &'static str {
    ["𝄫", "♭↓", "♭", "↓", "", "↑", "♯", "♯↑", "𝄪"]
        .get((a + 4) as usize)
        .copied()
        .unwrap_or("?")
}

// Show complete extra beats as dashes, and fractional beats as dots.
pub(super) fn extensions(n: &Note) -> (usize, usize) {
    let power = (2 - n.value).max(0) as usize;
    let beats = 1 << power;
    (
        2 * beats - (beats >> n.dots.min(power)) - 1,
        n.dots.saturating_sub(power),
    )
}

impl Page {
    pub(super) fn digits(&mut self, n: &Note, x: f32, s: Staff, carry: &mut layout::Carry) {
        let mut y = 2.;
        if n.heads.is_empty() {
            self.put(
                x,
                y,
                Shape::Digit {
                    text: "0".into(),
                    id: n.id.clone(),
                },
            );
        }
        for h in &n.heads {
            let Some(p) = h.pitch else { continue };
            let octave = i16::from(p.octave) - 4 - i16::from(p.step < s.tonic());
            self.put(
                x,
                y,
                Shape::Digit {
                    text: s.degree(p.step, p.alter, false),
                    id: h.id.clone(),
                },
            );
            for k in 0..octave.unsigned_abs() {
                let offset = 1.2 + f32::from(k) * 0.5;
                self.put(
                    x,
                    if octave > 0 {
                        y - offset
                    } else {
                        y + offset + f32::from((n.value - 2).max(0)) * 0.4
                    },
                    Shape::Dot,
                );
            }
            let key = Curve::Tie(n.voice, p.position(), h.tie_number);
            let top = y - 1.25 - f32::from(octave.max(0)) * 0.5;
            if h.tie.1
                && let Some((start, from, rise)) = carry.arcs.remove(&key)
            {
                self.arc(start, from, x, top, rise);
            }
            if h.tie.0 {
                carry.arcs.insert(key, (x, top, -0.9));
            }
            y -= 2.8 + f32::from(octave.unsigned_abs()) * 0.5;
        }
        for k in 0..(n.value - 2).max(0) {
            self.line(x - 0.7, 3. + f32::from(k) * 0.4, 1.4, 0., 0.13);
        }
        self.label(x, y.min(-0.8) + 1., &n.tuplet, 1.3);
        let (dashes, dots) = extensions(n);
        for k in 0..dots {
            self.put(x + 1. + k as f32 * 0.55, 2., Shape::Dot);
        }
        for k in 0..dashes {
            self.line(
                x + 1.2 + k as f32 * 1.6 + dots as f32 * 0.55,
                2.,
                1.,
                0.,
                0.13,
            );
        }
    }
}

impl Score {
    /// Like [`Score::layout`], with a choice of notation and reading aids.
    pub fn layout_with(&self, width: f32, height: f32, options: &LayoutOptions) -> Vec<Page> {
        self.view(options)
            .pages(width, height, None, options.large_print)
    }
    /// Like [`Score::excerpt`], with a choice of notation and reading aids.
    pub fn excerpt_with(&self, width: f32, bars_per_line: usize, options: &LayoutOptions) -> Page {
        let mut p = self
            .view(options)
            .pages(
                width,
                f32::MAX,
                Some(bars_per_line.max(1)),
                options.large_print,
            )
            .remove(0);
        p.height = p.systems.last().unwrap().1 + 0.6;
        p
    }

    fn view(&self, opt: &LayoutOptions) -> Cow<'_, Self> {
        use NotationMode::*;
        if opt.mode == Standard && !opt.names && !opt.colors && opt.wind.is_none() {
            return Cow::Borrowed(self);
        }
        if matches!(opt.mode, ChordChart | Nashville) {
            return Cow::Owned(Self {
                warnings: self.warnings.clone(),
                title: self.title.clone(),
                composer: self.composer.clone(),
                figure_height: self.figure_height,
                tuning: self.tuning.clone(),
                frames: vec![],
                names: vec![String::new()],
                short: vec![String::new()],
                bars: self.bars.iter().map(|b| b.chart(opt.mode)).collect(),
            });
        }
        let mut score = self.clone();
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
                    n.dx *= 1.8;
                    ids.get(opt.jianpu_voice) == Some(&n.voice)
                });
            }
        }
        for b in &mut score.bars {
            b.apply_view(opt);
        }
        Cow::Owned(score)
    }
}

impl Bar {
    // Keep source measure IDs and timing, but don't copy notes into a chart.
    fn chart(&self, mode: NotationMode) -> Self {
        let mut marks = vec![];
        let mut seen = BTreeSet::new();
        for m in &self.marks {
            if !matches!(
                m.kind.as_str(),
                "harmony" | "implied" | "rehearsal" | "words" | "segno" | "coda"
            ) {
                continue;
            }
            let text = match mode {
                NotationMode::Nashville => m.nashville.as_ref().unwrap_or(&m.text),
                _ => &m.text,
            };
            if seen.insert((m.time, &m.kind, text)) {
                marks.push(Mark::new(0, m.time, &m.kind, text.clone(), m.below));
            }
        }
        marks.sort_by_key(|m| m.time);
        Self {
            ids: self.ids.clone(),
            meters: self
                .meters
                .iter()
                .filter(|(j, _)| *j == 0)
                .cloned()
                .collect(),
            repeat: self.repeat,
            end: self.end.clone(),
            ending: self.ending.clone(),
            stop_ending: self.stop_ending,
            rests: self.rests,
            duration: self.duration,
            marks,
            staves: vec![Staff {
                strings: 0,
                lines: 5,
                mode,
                ..self.staves[0]
            }],
            styles: vec![(0, false)],
            ..Self::default()
        }
    }

    fn apply_view(&mut self, opt: &LayoutOptions) {
        use NotationMode::*;
        for n in &mut self.notes {
            let s = self.staves[n.staff];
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
                h.color = opt.colors.then_some(p.step as u8);
                let mut add = |kind: &str, text| {
                    let mut mark = Mark::new(n.staff, n.time, kind, text, true);
                    mark.dx = n.dx;
                    self.marks.push(mark);
                };
                if opt.names {
                    add("name", pitch_name(p.step, p.alter));
                }
                if let Some(label) = opt.wind.and_then(|w| p.wind(w)) {
                    add("wind", label);
                }
            }
        }
        for s in self.staves.iter_mut().filter(|s| s.pitched()) {
            s.mode = opt.mode;
            if opt.mode == Jianpu {
                s.grand = false;
            }
            if opt.mode == Chant {
                s.lines = 4;
                s.line = s.line.min(4);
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
