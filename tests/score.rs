use stand_engraver::{Page, Score, Shape};

fn score(measures: &str) -> Score {
    Score::parse(&format!(
        "<score-partwise><part>{measures}</part></score-partwise>"
    ))
    .unwrap()
}

#[test]
fn guitar_low_e_and_lyric() {
    let pages = score(r#"<measure id="pickup">
        <attributes><clef><sign>G</sign><clef-octave-change>-1</clef-octave-change></clef></attributes>
        <note id="bass"><pitch><step>E</step><octave>2</octave></pitch><duration>1</duration>
        <type>quarter</type><lyric><text>A &amp; B</text></lyric></note></measure>"#).layout(60.,80.);
    let p = &pages[0];
    let head = p
        .items
        .iter()
        .find(|i| matches!(&i.shape, Shape::Glyph { id, .. } if id == "bass"))
        .unwrap();
    // E2 sounds an octave below the E3 below the third lower ledger line.
    assert!((head.y - p.bars[0].y - 7.5).abs() < 0.001);
    let svg = p.svg();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    assert!(doc.descendants().any(|n| n.text() == Some("A & B")));
    let tree = resvg::usvg::Tree::from_str(&svg, &Default::default(), &Default::default()).unwrap();
    use resvg::tiny_skia::{Pixmap, Transform};
    let mut image = Pixmap::new(480, 640).unwrap();
    resvg::render(&tree, Transform::identity(), &mut image.as_mut());
    let [left, _, right, _] = head.bounds();
    let pixel = image
        .pixel(((left + right) * 4.) as u32, (head.y * 8.) as u32)
        .unwrap();
    assert_eq!(pixel.alpha(), 255);
}

#[test]
fn reflow_keeps_written_bars_chords_and_ties() {
    let measure = |i| {
        format!(
            r#"<measure id="m{i}">
        <note id="low"><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
        <note id="high"><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type></note>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><tie type="start"/></note>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type><tie type="stop"/></note>
    </measure>"#
        )
    };
    let bars = (0..12).map(measure).collect::<String>();
    let music = score(&bars);
    let pages = music.layout(36., 40.);
    assert!(pages.len() > music.layout(100., 140.).len());
    let anchors: Vec<_> = pages.iter().flat_map(|p| &p.bars).collect();
    assert_eq!(anchors.len(), 12);
    for (i, b) in anchors.iter().enumerate() {
        assert_eq!(b.ids, [format!("m{i}")]);
    }
    for Page { bars, items, .. } in pages {
        let xs = |key| {
            items
                .iter()
                .filter_map(|i| match &i.shape {
                    Shape::Glyph { id, .. } if id == key => Some(i.x),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(xs("low").len(), bars.len());
        assert_eq!(xs("low"), xs("high"));
        assert_eq!(
            items
                .iter()
                .filter(|i| matches!(i.shape, Shape::Arc { .. }))
                .count(),
            bars.len()
        );
    }
}

#[test]
fn rejects_invalid_staff() {
    let xml = "<score-partwise><part><measure>
        <note><staff>0</staff><rest/></note>
    </measure></part></score-partwise>";
    assert!(Score::parse(xml).is_err());
}
