use resvg::{tiny_skia, usvg};
use stand_engraver::{Page, Score, Shape};
use std::collections::BTreeSet;

#[test]
fn specimen_uses_the_whole_face_and_stays_inside_the_page() {
    let music = Score::parse(include_str!("alto.musicxml")).unwrap();
    for width in [48., 100.] {
        let mut codes = BTreeSet::new();
        for page in music.layout(width, 140.) {
            let svg = page.svg();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let defs: BTreeSet<_> = doc
                .descendants()
                .filter_map(|n| n.attribute("id"))
                .collect();
            for node in doc.descendants().filter(|n| n.has_tag_name("use")) {
                assert!(defs.contains(node.attribute("href").unwrap().trim_start_matches('#')));
            }
            for item in page.items {
                if let Shape::Glyph { code, .. } = item.shape {
                    let [l, t, r, b] = item.bounds();
                    assert!(
                        0. <= l && l < r && r <= page.width && 0. <= t && t < b && b <= page.height,
                        "U+{code:X}"
                    );
                    codes.insert(code);
                }
            }
        }
        assert_eq!(codes.len(), 86);
    }
}

fn row(notes: &str) -> Page {
    Score::parse(&format!(
        "<score-partwise><part><measure>{notes}</measure></part></score-partwise>"
    ))
    .unwrap()
    .excerpt(36., 1)
}

fn glyph_boxes(page: &Page, target: u16) -> impl Iterator<Item = [f32; 4]> + '_ {
    page.items
        .iter()
        .filter(move |item| matches!(item.shape, Shape::Glyph { code, .. } if code == target))
        .map(|item| item.bounds())
}

#[test]
fn double_flats_clear_the_chord_and_disjoint_signs_share_a_column() {
    let p = row(r#"
        <note><pitch><step>C</step><alter>-2</alter><octave>4</octave></pitch><duration>1</duration><stem>up</stem></note>
        <note><chord/><pitch><step>D</step><alter>1</alter><octave>4</octave></pitch><duration>1</duration></note>
        <note><chord/><pitch><step>C</step><alter>-2</alter><octave>5</octave></pitch><duration>1</duration></note>"#);
    let flats: Vec<_> = glyph_boxes(&p, 0xe264).collect();
    let heads: Vec<_> = glyph_boxes(&p, 0xe0a4).collect();
    let sharp = glyph_boxes(&p, 0xe262).next().unwrap();
    assert_eq!(heads.len(), 3);
    assert_eq!(flats.len(), 2);
    assert_eq!(flats[0][0], flats[1][0]);
    assert!(sharp[2] + 0.2 < flats[0][0]);
    assert!(heads.iter().all(|h| flats[0][2] + 0.2 < h[0]));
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
    for step in ["E", "F"] {
        let p = row(&["half", "quarter"].map(|value| format!(
            "<note><pitch><step>{step}</step><octave>4</octave></pitch><duration>1</duration><type>{value}</type></note>"
        )).join(""));
        let tree =
            usvg::Tree::from_str(&p.svg(), &Default::default(), &Default::default()).unwrap();
        let heads = [0xe0a3, 0xe0a4].map(|code| glyph_boxes(&p, code).next().unwrap());
        for px in [6., 8., 12.] {
            for phase in [0., 0.5] {
                let mut pix = tiny_skia::Pixmap::new(
                    (p.width * px).ceil() as u32,
                    (p.height * px).ceil() as u32,
                )
                .unwrap();
                let tr =
                    tiny_skia::Transform::from_scale(px / 8., px / 8.).post_translate(phase, phase);
                resvg::render(&tree, tr, &mut pix.as_mut());
                let [open, solid] = heads.map(|bounds| ink(&pix, bounds, px, phase));
                assert!(
                    open > 0.35 && solid - open > 0.20,
                    "{step} at {px}px: half {open}, black {solid}"
                );
            }
        }
    }
}
