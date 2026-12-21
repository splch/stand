use stand_engraver::{Page, Score, Shape};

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

fn bar(body: &str) -> Page {
    music(&format!("<measure>{body}</measure>")).excerpt(58., 1)
}

fn note(value: &str, extra: &str) -> String {
    format!(
        "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>{value}</type>{extra}</note>"
    )
}

fn glyphs(p: &Page) -> Vec<u16> {
    p.items
        .iter()
        .filter_map(|i| match i.shape {
            Shape::Glyph { code, .. } => Some(code),
            _ => None,
        })
        .collect()
}

#[test]
fn long_and_short_values_have_their_own_outlines() {
    for (value, sign, rest) in [
        ("maxima", 0xe95c, 0xe4e0),
        ("long", 0xe95d, 0xe4e1),
        ("breve", 0xe0a0, 0xe4e2),
        ("512th", 0xe24c, 0xe4ec),
        ("1024th", 0xe24e, 0xe4ed),
    ] {
        let p = bar(&format!(
            "{}<note><rest/><duration>1</duration><type>{value}</type></note>",
            note(value, "")
        ));
        let codes = glyphs(&p);
        assert!(codes.contains(&sign) && codes.contains(&rest), "{value}");
    }
}

#[test]
fn hidden_chord_head_supplies_the_note_value() {
    let head = "<note><chord/><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>";
    let lead = r#"<note print-object="no"><pitch><step>B</step><octave>3</octave></pitch><duration>2</duration><type>half</type></note>"#;
    let p = bar(&format!("{lead}{head}"));
    assert_eq!(glyphs(&p).iter().filter(|&&code| code == 0xe0a3).count(), 1);
    let orphan = format!("<score-partwise><part><measure>{head}</measure></part></score-partwise>");
    assert!(Score::parse(&orphan).is_err());
}

#[test]
fn grace_keeps_its_flag_and_lower_slur_between_beamed_notes() {
    let a = note("eighth", "<stem>down</stem><beam>begin</beam>");
    let grace = r#"<note><grace/><pitch><step>D</step><octave>4</octave></pitch>
        <type>16th</type><stem>up</stem>
        <notations><slur type="start" placement="below"/></notations></note>"#;
    let b = note(
        "eighth",
        r#"<stem>down</stem><beam>end</beam><notations><slur type="stop"/></notations>"#,
    );
    let p = bar(&format!("{a}{grace}{b}"));
    assert!(
        p.items
            .iter()
            .any(|i| matches!(i.shape, Shape::Line { dx, weight, .. } if dx > 2. && weight > 0.4))
    );
    assert!(
        p.items
            .iter()
            .any(|i| matches!(i.shape, Shape::Glyph { code: 0xe242, scale, .. } if scale < 1.))
    );
    assert!(
        p.items
            .iter()
            .any(|i| matches!(i.shape, Shape::Arc { rise, .. } if rise > 0.))
    );
}

#[test]
fn secondary_hooks_point_as_written() {
    for (hook, direction) in [("forward", 1.), ("backward", -1.)] {
        let a = note("eighth", "<beam>begin</beam>");
        let b = note(
            "16th",
            &format!(r#"<beam number="2">{hook} hook</beam><beam>continue</beam>"#),
        );
        let c = note("eighth", "<beam>end</beam>");
        let p = bar(&format!("{a}{b}{c}"));
        let beams = p.items.iter().filter_map(|i| match i.shape {
            Shape::Line { dx, weight, .. } if weight > 0.4 && dx != 0. => Some(dx),
            _ => None,
        });
        let hook = beams.min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
        assert_eq!(hook.signum(), direction);
    }
}

#[test]
fn nested_slurs_and_ties_keep_their_sides_across_systems() {
    let start = note(
        "quarter",
        r#"<notations><slur type="start" number="1" placement="above"/><tied type="start" placement="below"/></notations>"#,
    );
    let stop = note(
        "quarter",
        r#"<notations><slur type="stop" number="1"/><tied type="stop"/></notations>"#,
    );
    let inner = note(
        "quarter",
        r#"<notations><slur type="start" number="2" placement="below"/></notations>"#,
    );
    let p = music(&format!(
        "<measure>{start}{inner}</measure><measure>{}{stop}</measure>",
        inner.replace("start", "stop")
    ))
    .excerpt(58., 1);
    for (t, b) in &p.systems {
        let arcs = p.items.iter().filter_map(|i| match i.shape {
            Shape::Arc { rise, .. } if i.y >= *t && i.y <= *b => Some(rise),
            _ => None,
        });
        assert_eq!(arcs.clone().filter(|&r| r > 0.).count(), 2);
        assert_eq!(arcs.filter(|&r| r < 0.).count(), 1);
    }
}

#[test]
fn hidden_attributes_still_set_the_key_and_pitch() {
    let p = bar(
        r#"<attributes><key print-object="no"><fifths>1</fifths></key>
    <time print-object="no"><beats>8</beats><beat-type>8</beat-type></time>
    <clef print-object="no"><sign>F</sign><line>4</line></clef></attributes>
    <note><pitch><step>F</step><alter>1</alter><octave>3</octave></pitch><duration>1</duration><type>eighth</type><stem>none</stem></note>"#,
    );
    let head = p
        .items
        .iter()
        .find(|i| matches!(i.shape, Shape::Glyph { code: 0xe0a4, .. }))
        .unwrap();
    assert_eq!(head.y, p.bars[0].y + 1.);
    assert!(
        !glyphs(&p)
            .iter()
            .any(|c| matches!(c, 0xe062 | 0xe088 | 0xe262 | 0xe240 | 0xe241))
    );
    let [left, _, right, _] = head.bounds();
    assert!(!p.items.iter().any(|i| matches!(i.shape, Shape::Line { dx: 0., .. }) && (left..=right).contains(&i.x)));
}

#[test]
fn meter_and_mixed_tempo_runs_use_music_outlines() {
    let p = bar(r#"<attributes><time>
        <beats>3+2</beats><beat-type>8</beat-type>
        <beats>2</beats><beat-type>4</beat-type>
    </time></attributes>
    <direction><direction-type>
        <words>Allegro </words><words>&lt;font face="ScoreText"&gt;𝅘𝅥𝅭&lt;/font&gt; = 72</words>
    </direction-type></direction>
    <direction><direction-type><metronome>
        <beat-unit>16th</beat-unit><beat-unit-dot/><beat-unit-dot/><beat-unit>32nd</beat-unit>
    </metronome></direction-type></direction>"#);
    let codes = glyphs(&p);
    assert_eq!(codes.iter().filter(|&&c| c == 0xe08c).count(), 2);
    for code in [0xeca5, 0xeca9, 0xecab] {
        assert!(codes.contains(&code));
    }
    assert_eq!(codes.iter().filter(|&&c| c == 0xecb7).count(), 3);
    let svg = p.svg();
    assert!(
        svg.contains("Allegro")
            && svg.contains("72")
            && !svg.contains("&lt;font")
            && !svg.contains("𝅘𝅥")
    );
}

#[test]
fn a_numbered_slur_can_end_in_another_voice() {
    let a = note(
        "quarter",
        r#"<voice>2</voice><notations><slur type="start" number="1" placement="below"/></notations>"#,
    );
    let b = note(
        "quarter",
        r#"<voice>1</voice><notations><slur type="stop" number="1"/></notations>"#,
    );
    let p = music(&format!(
        "<measure>{a}</measure><measure>{b}</measure><measure>{}</measure>",
        note("quarter", "")
    ))
    .excerpt(58., 1);
    let mut arcs = p
        .items
        .iter()
        .filter(|i| matches!(i.shape, Shape::Arc { .. }));
    for &(top, bottom) in &p.systems[..2] {
        assert!((top..=bottom).contains(&arcs.next().unwrap().y));
    }
    assert!(arcs.next().is_none());
}
