use stand_engraver::{Score, Shape};

#[test]
fn strings_break_around_frets_and_bends_keep_their_targets() {
    for strings in 4..=8 {
        // The seven-string corpus fixture incorrectly declares six lines.
        let declared = if strings == 7 { 6 } else { strings };
        let xml = format!(
            r#"<score-partwise><part><measure>
          <attributes><clef><sign>TAB</sign></clef><staff-details><staff-lines>{declared}</staff-lines></staff-details></attributes>
          <note id="a"><pitch><step>E</step><octave>3</octave></pitch><duration>1</duration><type>quarter</type>
          <notations><technical><string>{strings}</string><fret>12</fret><bend><bend-alter>2</bend-alter></bend>
          <bend><bend-alter>-2</bend-alter><release/></bend></technical></notations></note>
          <note id="b"><unpitched/><duration>1</duration><type>quarter</type><notations><technical><string>1</string></technical></notations></note>
          </measure></part></score-partwise>"#
        );
        let p = Score::parse(&xml).unwrap().excerpt(60., 1);
        let frets: Vec<_> = p
            .items
            .iter()
            .filter(|i| matches!(i.shape, Shape::Fret { .. }))
            .collect();
        assert_eq!(frets.len(), 2);
        assert!((frets[0].y - frets[1].y - p.bars[0].height).abs() < 1e-5);
        for f in frets {
            assert!(!p.items.iter().any(
                |i| matches!(i.shape, Shape::Line { dx, dy: 0., .. } if i.y == f.y && i.x < f.x && i.x + dx > f.x)
            ));
        }
        let svg = p.svg();
        assert!(svg.contains(">12</text>") && svg.contains(">x</text>"));
        assert!(svg.contains("↑full ↓R"));
    }
}

#[test]
fn tab_connections_survive_a_system_break() {
    for (effect, target) in [
        ("tied", ('D', 2)),
        ("hammer-on", ('E', 4)),
        ("pull-off", ('C', 0)),
        ("slide", ('E', 4)),
    ] {
        let note = |kind, (step, fret)| {
            let mark = format!(r#"<{effect} type="{kind}"/>"#);
            let (outer, inner) = match effect {
                "tied" | "slide" => (mark.as_str(), ""),
                _ => ("", mark.as_str()),
            };
            format!(
                "<note><pitch><step>{step}</step><octave>4</octave></pitch>
                <duration>1</duration><notations>{outer}<technical>
                <string>1</string><fret>{fret}</fret>{inner}</technical></notations></note>"
            )
        };
        let score = Score::parse(&format!(
            "<score-partwise><part><measure><attributes><clef><sign>TAB</sign></clef></attributes>
             {}</measure><measure>{}</measure></part></score-partwise>",
            note("start", ('D', 2)),
            note("stop", target)
        ))
        .unwrap();
        let p = score.excerpt(50., 1);
        let (top, bottom) = p.systems[1];
        assert!(
            p.items.iter().any(|i| {
                (top..=bottom).contains(&i.y)
                    && match i.shape {
                        Shape::Line { dy, .. } => effect == "slide" && dy < 0.,
                        Shape::Arc { .. } => effect != "slide",
                        _ => false,
                    }
            }),
            "missing {effect} on the second system"
        );
    }
}

#[test]
fn drum_positions_and_similes_are_written_not_expanded() {
    let xml = r#"<score-partwise><part>
        <measure><attributes><clef><sign>percussion</sign></clef></attributes>
        <note id="hat"><unpitched><display-step>G</display-step><display-octave>5</display-octave></unpitched><duration>1</duration><type>quarter</type><notehead>x</notehead></note></measure>
        <measure><attributes><measure-style><measure-repeat type="start">1</measure-repeat></measure-style></attributes><note><rest/><duration>4</duration></note></measure>
        </part></score-partwise>"#;
    let p = Score::parse(xml).unwrap().excerpt(60., 2);
    assert_eq!(p.bars.len(), 2);
    assert!(p.items.iter().any(
        |i| matches!(&i.shape,Shape::Glyph { code: 0xe0a9, id, .. } if id == "hat" && i.y < p.bars[0].y)
    ));
    assert!(
        p.items
            .iter()
            .any(|i| matches!(i.shape, Shape::Glyph { code: 0xe500, .. }))
    );
}

#[test]
fn octave_shifts_do_not_change_strings_and_frets_have_room() {
    let note = |voice, fret| {
        format!(
            "<note><duration>1</duration><voice>{voice}</voice>
        <notations><technical><string>2</string><fret>{fret}</fret></technical></notations></note>"
        )
    };
    let xml = format!(
        r#"<score-partwise><part><measure>
        <attributes><clef><sign>TAB</sign></clef></attributes>
        <direction><direction-type><octave-shift type="down"/></direction-type></direction>
        {}<backup><duration>1</duration></backup>{}
    </measure></part></score-partwise>"#,
        note(1, 10),
        note(2, 13)
    );
    let p = Score::parse(&xml).unwrap().excerpt(58., 1);
    let frets: Vec<_> = p
        .items
        .iter()
        .filter(|i| matches!(i.shape, Shape::Fret { .. }))
        .collect();
    assert_eq!(frets.len(), 2);
    assert_eq!(frets[0].y, frets[1].y);
    assert!((frets[0].y - p.bars[0].y - p.bars[0].height / 5.).abs() < 0.001);
    let [a, b] = [frets[0].bounds(), frets[1].bounds()];
    assert!(a[2] < b[0] || b[2] < a[0]);
}
