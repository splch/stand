use stand_engraver::{Score, Shape};

fn music(content: &str) -> Score {
    Score::parse(&format!(
        "<score-partwise><part>{content}</part></score-partwise>"
    ))
    .unwrap()
}

#[test]
fn chord_symbols_and_verse_lines_have_room() {
    let beat = r#"<harmony><root><root-step>F</root-step><root-alter>1</root-alter></root><kind>major-seventh</kind><bass><bass-step>A</bass-step></bass></harmony>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type>
    <lyric number="1"><text>sunrise</text></lyric><lyric number="2"><text>moonlight</text></lyric></note>"#;
    let p = music(&format!("<measure>{}</measure>", beat.repeat(4))).excerpt(40., 1);
    let labels: Vec<_> = p
        .items
        .iter()
        .filter(|i| matches!(i.shape, Shape::Text { .. }))
        .collect();
    assert_eq!(labels.len(), 12);
    assert!(p.svg().contains("F♯Maj7/A"));
    for (i, a) in labels.iter().enumerate() {
        let [l, t, r, b] = a.bounds();
        assert!(l >= 0. && r <= p.width && t >= 0. && b <= p.height);
        for other in &labels[..i] {
            let [x, y, u, v] = other.bounds();
            assert!(l >= u || r <= x || t >= v || b <= y);
        }
    }
}

#[test]
fn one_rest_keeps_all_written_ids() {
    let rest = "<note><rest/><duration>4</duration></note>";
    let measures = format!(
        r#"<measure id="a">
            <attributes><measure-style><multiple-rest>2</multiple-rest></measure-style></attributes>
            {rest}
        </measure>
        <measure id="b">{rest}</measure>"#
    );
    let p = music(&measures).excerpt(50., 2);
    assert_eq!(p.bars.len(), 1);
    assert_eq!(p.bars[0].ids, ["a", "b"]);
    assert!(p.svg().contains(">2</text>"));
}

#[test]
fn cross_staff_chord_aligns_heads() {
    let p = music(r#"<measure><attributes><staves>2</staves><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
    <note><chord/><pitch><step>A</step><octave>3</octave></pitch><duration>1</duration><staff>2</staff></note></measure>"#).excerpt(50., 1);
    let heads: Vec<_> = p
        .items
        .iter()
        .filter(|i| matches!(i.shape, Shape::Glyph { code: 0xe0a4, .. }))
        .collect();
    assert_eq!(heads.len(), 2);
    assert_eq!(heads[0].x, heads[1].x);
    assert!(heads[0].y < heads[1].y);
}

#[test]
fn mid_measure_clef_precedes_the_new_pitch_position() {
    let c = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>";
    let bass = "<attributes><clef><sign>F</sign><line>4</line></clef></attributes>";
    let p = music(&format!("<measure>{c}{bass}{c}</measure>")).excerpt(50., 1);
    let bass = p
        .items
        .iter()
        .find(|i| matches!(i.shape, Shape::Glyph { code: 0xe062, .. }))
        .unwrap();
    let mut heads = p
        .items
        .iter()
        .filter(|i| matches!(i.shape, Shape::Glyph { code: 0xe0a4, .. }));
    assert!(
        heads
            .clone()
            .any(|i| i.x < bass.x && i.y > p.bars[0].y + p.bars[0].height)
    );
    assert!(heads.any(|i| i.x > bass.x && i.y < p.bars[0].y));
}

#[test]
fn beam_between_staves_and_cross_system_wedge() {
    let measures = r#"<measure><attributes><staves>2</staves><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
    <direction><direction-type><wedge type="crescendo"/></direction-type></direction>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type><staff>1</staff><beam>begin</beam></note>
    <note><pitch><step>A</step><octave>3</octave></pitch><duration>1</duration><type>eighth</type><staff>2</staff><beam>end</beam></note></measure>
    <measure><note><rest/><duration>4</duration></note><direction><direction-type><wedge type="stop"/></direction-type></direction></measure>"#;
    let p = music(measures).excerpt(56., 1);
    assert_eq!(p.systems.len(), 2);
    let bar = &p.bars[0];
    assert!(p.items.iter().any(
        |i| matches!(i.shape, Shape::Line { dx, weight, .. } if dx > 1. && weight > 0.4)
            && i.y > bar.y + 4.
            && i.y < bar.y + bar.height - 4.
    ));
    assert_eq!(
        p.items
            .iter()
            .filter(|i| matches!(i.shape, Shape::Line { dy, weight: 0.13, .. } if dy != 0.))
            .count(),
        4
    );
    assert!(p.systems[0].1 < p.systems[1].0);
}
