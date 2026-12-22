mod common;
use common::{glyphs, part};
use stand_engraver::{Item, Page, Score, Shape};

#[test]
fn chord_symbols_and_verse_lines_have_room() {
    let beat = r#"<harmony><root><root-step>F</root-step><root-alter>1</root-alter></root><kind>major-seventh</kind><bass><bass-step>A</bass-step></bass></harmony>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>quarter</type>
    <lyric number="1"><text>sunrise</text></lyric><lyric number="2"><text>moonlight</text></lyric></note>"#;
    let p = part(&format!("<measure>{}</measure>", beat.repeat(4))).excerpt(40., 1);
    let text = |i: &&Item| matches!(i.shape, Shape::Text { .. });
    assert_eq!(p.items.iter().filter(text).count(), 12);
    assert!(p.svg().contains("F♯Maj7/A"));
    assert_clear(&p);
}

fn assert_clear(p: &Page) {
    let text = |i: &&Item| matches!(i.shape, Shape::Text { .. });
    let labels: Vec<_> = p.items.iter().filter(text).map(Item::bounds).collect();
    for (i, [l, t, r, b]) in labels.iter().enumerate() {
        assert!(*l >= 0. && *r <= p.width && *t >= 0. && *b <= p.height);
        for [x, y, u, v] in &labels[..i] {
            assert!(l >= u || r <= x || t >= v || b <= y);
        }
    }
}

#[test]
fn chord_diagrams_clear_the_title_and_fret_numbers() {
    let mut score = part(&format!("<measure>{}</measure>", note("quarter", "")));
    score.title = "A title over the diagrams".into();
    score.frames = vec![("D".into(), vec![-1, 10, 12, 11, 10, 0]); 12];
    assert_clear(&score.layout(60., 80.)[0]);
}

#[test]
fn one_rest_keeps_all_written_ids() {
    let rest = "<note><rest/><duration>4</duration></note>";
    let excerpt = |second: &str| {
        let measures = format!(
            r#"<measure id="a">
                <attributes><measure-style><multiple-rest>2</multiple-rest></measure-style></attributes>
                {rest}
            </measure>
            <measure id="b">{second}{rest}</measure>"#
        );
        part(&measures).excerpt(50., 2)
    };
    let p = excerpt("");
    assert_eq!(p.bars.len(), 1);
    assert_eq!(p.bars[0].ids, ["a", "b"]);
    assert!(p.svg().contains(">2</text>"));
    for change in [
        r#"<barline location="left"><repeat direction="forward"/></barline>"#,
        r#"<barline location="left"><ending type="start" number="1"/></barline>"#,
        "<attributes><time><beats>3</beats><beat-type>4</beat-type></time></attributes>",
    ] {
        assert_eq!(excerpt(change).bars.len(), 2, "{change}");
    }
}

#[test]
fn octave_shifts_move_the_written_note() {
    let head = |size| {
        let p = bar(&format!(
            r#"<direction><direction-type><octave-shift type="down" size="{size}"/></direction-type></direction>
            {}"#,
            note("quarter", "")
        ));
        glyphs(&p, 0xe0a4).next().unwrap().y - p.bars[0].y
    };
    assert_eq!([head(15) - head(8), head(22) - head(8)], [3.5, 7.]);
}

#[test]
fn cross_staff_chord_aligns_heads() {
    let p = part(r#"<measure><attributes><staves>2</staves><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
    <note><chord/><pitch><step>A</step><octave>3</octave></pitch><duration>1</duration><staff>2</staff></note></measure>"#).excerpt(50., 1);
    let heads: Vec<_> = glyphs(&p, 0xe0a4).collect();
    assert_eq!(heads.len(), 2);
    assert_eq!(heads[0].x, heads[1].x);
    assert!(heads[0].y < heads[1].y);
}

#[test]
fn mid_measure_clef_precedes_the_new_pitch_position() {
    let c = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>";
    let bass = "<attributes><clef><sign>F</sign><line>4</line></clef></attributes>";
    let p = part(&format!("<measure>{c}{bass}{c}</measure>")).excerpt(50., 1);
    let bass = glyphs(&p, 0xe062).next().unwrap();
    let mut heads = glyphs(&p, 0xe0a4);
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
    let p = part(measures).excerpt(56., 1);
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
            .filter(|i| matches!(i.shape, Shape::Line { dx, dy, .. } if dx * dy != 0.))
            .count(),
        4
    );
    assert!(p.systems[0].1 < p.systems[1].0);
}

fn bar(body: &str) -> Page {
    part(&format!("<measure>{body}</measure>")).excerpt(58., 1)
}

fn note(value: &str, extra: &str) -> String {
    format!(
        "<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>{value}</type>{extra}</note>"
    )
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
        for code in [sign, rest] {
            assert_eq!(glyphs(&p, code).count(), 1, "{value}");
        }
    }
}

#[test]
fn hidden_chord_head_supplies_the_note_value() {
    let head = "<note><chord/><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>";
    let lead = r#"<note print-object="no"><pitch><step>B</step><octave>3</octave></pitch><duration>2</duration><type>half</type></note>"#;
    let p = bar(&format!("{lead}{head}"));
    assert_eq!(glyphs(&p, 0xe0a3).count(), 1);
    let orphan = format!("<score-partwise><part><measure>{head}</measure></part></score-partwise>");
    assert!(Score::parse_strict(&orphan).is_err());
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
    let flag = glyphs(&p, 0xe242).next().unwrap();
    assert!(matches!(flag.shape, Shape::Glyph { scale, .. } if scale < 1.));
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
    let p = part(&format!(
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
    let head = glyphs(&p, 0xe0a4).next().unwrap();
    assert_eq!(head.y, p.bars[0].y + 1.);
    for code in [0xe062, 0xe088, 0xe262, 0xe240, 0xe241] {
        assert_eq!(glyphs(&p, code).count(), 0);
    }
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
    for (code, count) in [
        (0xe08c, 2),
        (0xeca5, 1),
        (0xeca9, 1),
        (0xecab, 1),
        (0xecb7, 3),
    ] {
        assert_eq!(glyphs(&p, code).count(), count);
    }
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
    let p = part(&format!(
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

#[test]
fn a_chord_prints_each_articulation_once() {
    let marks = "<notations><articulations><staccato/></articulations></notations>";
    for (first, second) in [(marks, ""), ("", marks), (marks, marks)] {
        let p = bar(&format!(
            "{}{}",
            note("quarter", first),
            note("quarter", second).replacen("<note>", "<note><chord/>", 1)
        ));
        assert_eq!(glyphs(&p, 0xe4a2).count(), 1);
    }
}
