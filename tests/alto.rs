mod common;
use common::*;
use resvg::{tiny_skia, usvg};
use stand_engraver::{Page, Score, Shape};
use std::collections::BTreeSet;

#[test]
fn specimen_glyphs_are_defined_and_stay_inside_the_page() {
    let music = Score::parse(include_str!("alto.musicxml")).unwrap();
    for width in [48., 100.] {
        for page in music.layout(width, 140.) {
            let svg = page.svg();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let ids = doc.descendants().filter_map(|n| n.attribute("id"));
            let defs: BTreeSet<_> = ids.collect();
            for node in doc.descendants().filter(|n| n.has_tag_name("use")) {
                assert!(defs.contains(&node.attribute("href").unwrap()[1..]));
            }
            for item in page.items {
                if let Shape::Glyph { code, .. } = item.shape {
                    let [l, t, r, b] = item.bounds();
                    let across = 0. <= l && l < r && r <= page.width;
                    let down = 0. <= t && t < b && b <= page.height;
                    assert!(across && down, "U+{code:X}");
                }
            }
        }
    }
}

fn row(notes: &str) -> Page {
    part(&measures(&[notes])).excerpt(36., 1)
}

fn boxes(page: &Page, code: u16) -> Vec<[f32; 4]> {
    glyphs(page, code).map(|item| item.bounds()).collect()
}

fn separate(boxes: &[[f32; 4]]) -> bool {
    boxes.windows(2).all(|p| p[0][2] < p[1][0])
}

#[test]
fn double_flats_clear_the_chord_and_disjoint_signs_share_a_column() {
    let flat = |pitch| note(pitch, 1, "").replace("<alter>0", "<alter>-2");
    let (sharp, high) = (note("D#4", 1, ""), flat("C5"));
    let p = row(&(flat("C4") + &in_chord(&sharp) + &in_chord(&high)));
    let (flats, heads) = (boxes(&p, 0xe264), boxes(&p, 0xe0a4));
    assert_eq!((heads.len(), flats.len()), (3, 2));
    assert_eq!(flats[0][0], flats[1][0]);
    assert!(boxes(&p, 0xe262)[0][2] + 0.2 < flats[0][0]);
    assert!(heads.iter().all(|h| flats[0][2] + 0.2 < h[0]));
}

#[test]
fn compressed_sixteenths_clear_the_key_and_ledger_lines() {
    let mut notes = String::from(
        "<attributes><divisions>4</divisions><key><fifths>-4</fifths></key></attributes>",
    );
    for (i, step) in "CCFGFGFGFGFG".chars().enumerate() {
        let beam = ["begin", "continue", "continue", "end"][i % 4];
        let n = note(&format!("{step}4"), 1, &format!("<beam>{beam}</beam>"));
        notes += &n.replace("quarter", "16th");
    }
    let page = row(&notes);
    let (flats, heads) = (boxes(&page, 0xe260), boxes(&page, 0xe0a4));
    assert_eq!((flats.len(), heads.len()), (4, 12));
    assert!(separate(&flats) && flats[3][2] < heads[0][0] && separate(&heads));
    let bottom = page.bars[0].y + page.bars[0].height;
    let ledgers = strokes(&page).filter(|(i, _, dy, _)| *dy == 0. && i.y > bottom);
    let [(a, dx, ..), (b, ..)] = ledgers.collect::<Vec<_>>()[..] else {
        panic!("two ledger lines")
    };
    assert!(a.x + dx < b.x);
}

const TURN: &str = "<notations><ornaments><turn/></ornaments></notations>";

#[test]
fn adjacent_turns_stay_separate_at_minimum_width() {
    let turns = boxes(&row(&note("G4", 1, TURN).repeat(16)), 0xe567);
    assert_eq!(turns.len(), 16);
    assert!(separate(&turns));
    assert!(turns.iter().all(|turn| turn[1] == turns[0][1]));
}

#[test]
fn turn_clears_both_voices_in_either_order() {
    let upper = note("D5", 4, "<voice>1</voice><stem>up</stem>").replace("whole", "quarter");
    let lower = format!("<voice>2</voice><stem>down</stem>{TURN}");
    let lower = note("G4", 4, &lower).replace("whole", "quarter");
    for (a, b) in [(&upper, &lower), (&lower, &upper)] {
        let page = row(&format!("{a}{BACK}{b}"));
        let mut strokes = strokes(&page);
        let stem = strokes.find(|s| s.1 == 0. && s.2 < 0.).unwrap().0;
        assert!(boxes(&page, 0xe567)[0][3] < stem.bounds()[1]);
    }
}

// Sum pixel opacity over a glyph's box in square staff spaces.
fn ink(pix: &tiny_skia::Pixmap, bounds: [f32; 4], px: f32, phase: f32) -> f32 {
    let [left, top, right, bottom] = bounds.map(|v| v * px + phase);
    let mut total = 0.;
    for y in top.floor() as u32..bottom.ceil() as u32 {
        for x in left.floor() as u32..right.ceil() as u32 {
            total += f32::from(pix.pixel(x, y).unwrap().alpha());
        }
    }
    total / (255. * px * px)
}

#[test]
fn half_notes_stay_distinct_on_and_between_staff_lines() {
    for pitch in ["E4", "F4"] {
        let p = row(&(note(pitch, 2, "") + &note(pitch, 1, "")));
        let options = Default::default();
        let tree = usvg::Tree::from_str(&p.svg(), &options, &Default::default()).unwrap();
        for px in [6., 8., 12.] {
            for phase in [0., 0.5] {
                let [w, h] = [p.width, p.height].map(|v| (v * px).ceil() as u32);
                let mut pix = tiny_skia::Pixmap::new(w, h).unwrap();
                let scale = tiny_skia::Transform::from_scale(px / 8., px / 8.);
                resvg::render(&tree, scale.post_translate(phase, phase), &mut pix.as_mut());
                let [open, solid] =
                    [0xe0a3, 0xe0a4].map(|code| ink(&pix, boxes(&p, code)[0], px, phase));
                assert!(
                    open > 0.35 && solid - open > 0.20,
                    "{pitch} at {px}px: half {open}, black {solid}"
                );
            }
        }
    }
}

#[test]
fn key_signatures_follow_the_clef_line_and_staff_height() {
    let sharp = "<fifths>1</fifths>";
    let quarter_sharp = "<key-step>F</key-step><key-alter>0.5</key-alter>";
    for (clef, line, lines, change, key, code, pitch) in [
        ("C", 4, 5, 0, sharp, 0xe262, "F4"),
        ("G", 2, 4, 0, sharp, 0xe262, "F4"),
        ("F", 4, 5, -1, quarter_sharp, 0xe282, "F2"),
    ] {
        let page = row(&format!(
            "<attributes><key>{key}</key><clef><sign>{clef}</sign><line>{line}</line>
            <clef-octave-change>{change}</clef-octave-change></clef>
            <staff-details><staff-lines>{lines}</staff-lines></staff-details></attributes>{}",
            note(pitch, 1, "")
        ));
        let y = |code| glyphs(&page, code).next().unwrap().y;
        assert_eq!(y(code), y(0xe0a4), "{clef} clef on line {line}");
    }
}
