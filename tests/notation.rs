mod common;
use common::*;
use resvg::{tiny_skia, usvg};
use stand_engraver::{Item, NotationMode, Page, Score, Shape};

const BASS: &str = "<attributes><clef><sign>F</sign></clef></attributes>";

#[test]
fn guitar_low_e_and_lyric() {
    let clef = "<attributes><clef><sign>G</sign><clef-octave-change>-1</clef-octave-change></clef></attributes>";
    let e = note("E2", 1, "<lyric><text>A &amp; B</text></lyric>");
    let p = &part(&measures(&[&format!("{clef}{e}")])).layout(60., 80.)[0];
    let head = glyphs(p, 0xe0a4).next().unwrap();
    // E2 sounds an octave below the E3 below the third lower ledger line.
    assert!((head.y - p.bars[0].y - 7.5).abs() < 0.001);
    let svg = p.svg();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    assert!(doc.descendants().any(|n| n.text() == Some("A & B")));
    let tree = usvg::Tree::from_str(&svg, &Default::default(), &Default::default()).unwrap();
    let mut image = tiny_skia::Pixmap::new(480, 640).unwrap();
    resvg::render(&tree, Default::default(), &mut image.as_mut());
    let [left, _, right, _] = head.bounds();
    let pixel = image.pixel(((left + right) * 4.) as u32, (head.y * 8.) as u32);
    assert_eq!(pixel.unwrap().alpha(), 255);
}

#[test]
fn reflow_keeps_written_bars_chords_and_ties() {
    let body = [
        note("C4", 1, "").replacen("<note>", r#"<note id="low">"#, 1),
        note("E4", 1, "").replacen("<note>", r#"<note id="high"><chord/>"#, 1),
        note("G4", 1, r#"<tie type="start"/>"#),
        note("G4", 1, r#"<tie type="stop"/>"#),
    ]
    .concat();
    let measure = |i| format!(r#"<measure id="m{i}">{body}</measure>"#);
    let music = part(&(0..36).map(measure).collect::<String>());
    let pages = music.layout(36., 24.);
    assert!(pages.len() > music.layout(100., 140.).len());
    let ids = pages.iter().flat_map(|p| &p.bars).flat_map(|b| &b.ids);
    assert!(ids.eq(&(0..36).map(|i| format!("m{i}")).collect::<Vec<_>>()));
    for page in pages {
        let xs = |key| -> Vec<_> {
            let named = |i: &&Item| matches!(&i.shape, Shape::Glyph { id, .. } if id == key);
            page.items.iter().filter(named).map(|i| i.x).collect()
        };
        assert_eq!(xs("low").len(), page.bars.len());
        assert_eq!(xs("low"), xs("high"));
        assert_eq!(arcs(&page).len(), page.bars.len());
    }
}

#[test]
fn chord_symbols_and_verse_lines_have_room() {
    let harmony = "<harmony><root><root-step>F</root-step><root-alter>1</root-alter></root>
        <kind>major-seventh</kind><bass><bass-step>A</bass-step></bass></harmony>";
    let lyrics = r#"<lyric number="1"><text>sunrise</text></lyric>
        <lyric number="2"><text>moonlight</text></lyric>"#;
    let beat = format!("{harmony}{}", note("C4", 1, lyrics));
    let p = part(&measures(&[&beat.repeat(4)])).excerpt(40., 1);
    assert_eq!(texts(&p).len(), 12);
    find(&p, "F♯Maj7/A");
    assert_clear(&p);
}

#[test]
fn chord_diagrams_clear_the_title_and_fret_numbers() {
    let mut score = part(&measures(&[&note("C4", 1, "")]));
    score.title = "A title over the diagrams".into();
    score.frames = vec![("D".into(), vec![-1, 10, 12, 11, 10, 0]); 12];
    assert_clear(&score.layout(60., 80.)[0]);
}

#[test]
fn wrapped_credits_and_the_first_staff_keep_clear() {
    let words = r#"<direction placement="above"><direction-type><words>Slowly</words></direction-type></direction>"#;
    let mut score = part(&measures(&[&format!("{words}{}", note("C4", 4, ""))]));
    score.title = "A title long enough to wrap over the first staff ".repeat(2);
    score.rights = "A notice long enough to wrap at the foot of the page. ".repeat(3);
    assert_clear(&score.layout(60., 80.)[0]);
}

#[test]
fn one_rest_keeps_all_written_ids() {
    let excerpt = |second: &str| {
        let rest = "<note><rest/><duration>4</duration></note>";
        part(&format!(
            r#"<measure id="a"><attributes><measure-style><multiple-rest>2</multiple-rest>
            </measure-style></attributes>{rest}</measure><measure id="b">{second}{rest}</measure>"#
        ))
        .excerpt(50., 2)
    };
    let p = excerpt("");
    assert_eq!(p.bars.len(), 1);
    assert_eq!(p.bars[0].ids, ["a", "b"]);
    find(&p, "2");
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
        let shift = format!(r#"<octave-shift type="down" size="{size}"/>"#);
        let p = bars(&[&format!("{}{}", direction(&shift), note("C4", 1, ""))]);
        glyphs(&p, 0xe0a4).next().unwrap().y - p.bars[0].y
    };
    let octaves = [head(15) - head(8), head(22) - head(15)];
    assert!(octaves.iter().all(|d| (d - 3.5).abs() < 1e-4));
}

const GRAND: &str =
    r#"<attributes><staves>2</staves><clef number="2"><sign>F</sign></clef></attributes>"#;

#[test]
fn cross_staff_chord_aligns_heads() {
    let a = in_chord(&note("A3", 1, "<staff>2</staff>"));
    let p = bars(&[&format!("{GRAND}{}{a}", note("E4", 1, ""))]);
    let heads: Vec<_> = glyphs(&p, 0xe0a4).collect();
    assert_eq!(heads.len(), 2);
    assert_eq!(heads[0].x, heads[1].x);
    assert!(heads[0].y < heads[1].y);
}

#[test]
fn mid_measure_clef_precedes_the_new_pitch_position() {
    let c = note("C4", 1, "");
    let p = bars(&[&format!("{c}{BASS}{c}")]);
    let clef = glyphs(&p, 0xe062).next().unwrap();
    let mut heads = glyphs(&p, 0xe0a4);
    let bottom = p.bars[0].y + p.bars[0].height;
    assert!(heads.clone().any(|i| i.x < clef.x && i.y > bottom));
    assert!(heads.any(|i| i.x > clef.x && i.y < p.bars[0].y));
}

#[test]
fn a_chant_clef_stays_on_its_line() {
    let body = format!("{}{BASS}{}", note("G4", 1, ""), note("F3", 1, ""));
    let p = part(&measures(&[&body])).excerpt_with(58., 1, &view(NotationMode::Chant));
    let clef = glyphs(&p, 0xe902).next().unwrap();
    assert_eq!(clef.y, glyphs(&p, 0xe990).last().unwrap().y);
}

#[test]
fn beam_between_staves_and_cross_system_wedge() {
    let wedge = |ty| direction(&format!(r#"<wedge type="{ty}"/>"#));
    let a = valued("eighth", "<beam>begin</beam>");
    let b = valued("eighth", "<staff>2</staff><beam>end</beam>");
    let p = bars(&[
        &format!("{GRAND}{}{a}{b}", wedge("crescendo")),
        &format!(
            "<note><rest/><duration>4</duration></note>{}",
            wedge("stop")
        ),
    ]);
    assert_eq!(p.systems.len(), 2);
    let bar = &p.bars[0];
    let between = bar.y + 4.0..bar.y + bar.height - 4.;
    assert!(strokes(&p).any(|(i, dx, _, w)| dx > 1. && w > 0.4 && between.contains(&i.y)));
    assert_eq!(strokes(&p).filter(|s| s.1 * s.2 != 0.).count(), 4);
    assert!(p.systems[0].1 < p.systems[1].0);
}

#[test]
fn hidden_chord_head_supplies_the_note_value() {
    let head = in_chord(&note("C4", 2, "")).replace("<type>half</type>", "");
    let lead = note("B3", 2, "").replacen("<note>", r#"<note print-object="no">"#, 1);
    assert_eq!(glyphs(&bars(&[&(lead + &head)]), 0xe0a3).count(), 1);
}

#[test]
fn grace_keeps_its_flag_and_lower_slur_between_beamed_notes() {
    let a = valued("eighth", "<stem>down</stem><beam>begin</beam>");
    let grace = r#"<note><grace/><pitch><step>D</step><octave>4</octave></pitch>
        <type>16th</type><stem>up</stem>
        <notations><slur type="start" placement="below"/></notations></note>"#;
    let slur = r#"<notations><slur type="stop"/></notations>"#;
    let b = valued(
        "eighth",
        &format!("<stem>down</stem><beam>end</beam>{slur}"),
    );
    let p = bars(&[&format!("{a}{grace}{b}")]);
    assert!(strokes(&p).any(|(_, dx, _, w)| dx > 2. && w > 0.4));
    let flag = glyphs(&p, 0xe242).next().unwrap();
    assert!(matches!(flag.shape, Shape::Glyph { scale, .. } if scale < 1.));
    assert!(arcs(&p).iter().any(|a| a.1 > 0.));
}

#[test]
fn secondary_hooks_point_as_written() {
    for (hook, direction) in [("forward", 1.), ("backward", -1.)] {
        let p = bars(&[&[
            valued("eighth", "<beam>begin</beam>"),
            valued(
                "16th",
                &format!(r#"<beam number="2">{hook} hook</beam><beam>continue</beam>"#),
            ),
            valued("eighth", "<beam>end</beam>"),
        ]
        .concat()]);
        let beams = strokes(&p).filter(|s| s.3 > 0.4 && s.1 != 0.).map(|s| s.1);
        let hook = beams.min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
        assert_eq!(hook.signum(), direction);
    }
}

#[test]
fn nested_slurs_and_ties_keep_their_sides_across_systems() {
    let noted = |marks: &str| note("C4", 1, &format!("<notations>{marks}</notations>"));
    let inner = noted(r#"<slur type="start" number="2" placement="below"/>"#);
    let p = bars(&[
        &(noted(r#"<slur type="start" placement="above"/><tied type="start" placement="below"/>"#)
            + &inner),
        &(inner.replace("start", "stop") + &noted(r#"<slur type="stop"/><tied type="stop"/>"#)),
    ]);
    for (t, b) in &p.systems {
        let arcs = arcs(&p).into_iter().filter(|a| (t..=b).contains(&&a.0.y));
        let (below, above): (Vec<_>, Vec<_>) = arcs.partition(|a| a.1 > 0.);
        assert_eq!((below.len(), above.len()), (2, 1));
    }
}

#[test]
fn hidden_attributes_still_set_the_key_and_pitch() {
    let p = bars(&[
        r#"<attributes><key print-object="no"><fifths>1</fifths></key>
        <time print-object="no"><beats>8</beats><beat-type>8</beat-type></time>
        <clef print-object="no"><sign>F</sign></clef></attributes>
        <note><pitch><step>F</step><alter>1</alter><octave>3</octave></pitch><duration>1</duration>
        <type>eighth</type><stem>none</stem></note>"#,
    ]);
    let head = glyphs(&p, 0xe0a4).next().unwrap();
    assert_eq!(head.y, p.bars[0].y + 1.);
    for code in [0xe062, 0xe088, 0xe262, 0xe240, 0xe241] {
        assert_eq!(glyphs(&p, code).count(), 0);
    }
    let [left, _, right, _] = head.bounds();
    assert!(!strokes(&p).any(|(i, dx, ..)| dx == 0. && (left..=right).contains(&i.x)));
}

#[test]
fn meter_and_mixed_tempo_runs_use_music_outlines() {
    let time = "<attributes><time><beats>3+2</beats><beat-type>8</beat-type>
        <beats>2</beats><beat-type>4</beat-type></time></attributes>";
    let words = "<words>Allegro </words>|<words>&lt;font face=\"ScoreText\"&gt;\u{1d15f}\u{1d16d}&lt;/font&gt; = 72</words>";
    let tempo = "<metronome><beat-unit>16th</beat-unit><beat-unit-dot/><beat-unit-dot/>
        <beat-unit>32nd</beat-unit></metronome>";
    let p = bars(&[&format!("{time}{}{}", direction(words), direction(tempo))]);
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
    assert!(["Allegro", "72"].iter().all(|s| svg.contains(s)));
    assert!(!["&lt;font", "\u{1d15f}"].iter().any(|s| svg.contains(s)));
}

#[test]
fn a_numbered_slur_can_end_in_another_voice() {
    let slur = |voice, ty| {
        let slur = format!(r#"<slur type="{ty}" placement="below"/>"#);
        note(
            "C4",
            1,
            &format!("<voice>{voice}</voice><notations>{slur}</notations>"),
        )
    };
    let p = bars(&[&slur(2, "start"), &slur(1, "stop"), &note("C4", 1, "")]);
    let arcs = arcs(&p);
    assert_eq!(arcs.len(), 2);
    for (&(top, bottom), arc) in p.systems.iter().zip(arcs) {
        assert!((top..=bottom).contains(&arc.0.y));
    }
}

#[test]
fn a_chord_prints_each_articulation_once() {
    let marks = "<notations><articulations><staccato/></articulations></notations>";
    for (first, second) in [(marks, ""), ("", marks), (marks, marks)] {
        let p = bars(&[&(note("C4", 1, first) + &in_chord(&note("C4", 1, second)))]);
        assert_eq!(glyphs(&p, 0xe4a2).count(), 1);
    }
}

fn heights(p: &Page, code: u16) -> Vec<f32> {
    let mut heads: Vec<_> = glyphs(p, code).collect();
    heads.sort_by(|a, b| a.x.total_cmp(&b.x));
    let height = |i: &&Item| ((i.y - p.bars[0].y) * 2.).round() / 2.;
    heads.iter().map(height).collect()
}

#[test]
fn clefs_and_octave_shifts_apply_by_time_across_voices() {
    let c = note("C5", 2, "");
    let shift = |ty| direction(&format!(r#"<octave-shift type="{ty}"/>"#));
    for (change, end, distance) in [(BASS, "", -6.), (&shift("down"), &shift("stop"), 3.5)] {
        let p = bars(&[&format!("{c}{change}{c}{end}{BACK}{c}{c}")]);
        let y = heights(&p, 0xe0a3);
        assert_eq!((y[0], y[2]), (y[1], y[3]));
        assert_eq!(y[2] - y[0], distance);
    }
}

#[test]
fn accidentals_follow_time_not_file_order() {
    // The second voice has the earlier sharp, so the first voice needs no repeat.
    let first = note("G4", 2, "") + &note("F#4", 2, "");
    let second = note("F#4", 1, "") + &note("A4", 1, "");
    let p = bars(&[&format!("{first}{BACK}{second}")]);
    let sharp = glyphs(&p, 0xe262).next().unwrap();
    assert_eq!(glyphs(&p, 0xe262).count(), 1);
    assert!(glyphs(&p, 0xe0a3).any(|i| i.x > sharp.x + 3.));
    // A tied sharp needs no sign, but a later one does.
    let later = note("F#4", 2, r#"<tie type="stop"/>"#) + &note("F#4", 2, "");
    let p = bars(&[&note("F#4", 4, r#"<tie type="start"/>"#), &later]);
    assert_eq!(glyphs(&p, 0xe262).count(), 2);
}

#[test]
fn curves_pair_their_ends_or_disappear() {
    let slur = |pitch, ty, staff| {
        let slur = format!(r#"<notations><slur type="{ty}"/></notations>"#);
        note(pitch, 2, &format!("<staff>{staff}</staff>{slur}"))
    };
    let (start, stop) = (slur("C4", "start", 2), slur("C5", "stop", 1));
    let p = bars(&[&format!("{GRAND}{start}{stop}")]);
    let [(arc, _)] = arcs(&p)[..] else {
        panic!("one slur between staves")
    };
    assert!(matches!(arc.shape, Shape::Arc { dy, .. } if dy < -3.));
    let c = note("C4", 4, "");
    assert!(arcs(&bars(&[&slur("C4", "start", 1), &c, &c])).is_empty());
    // A tie never joins two heads of one chord.
    let tied = |ty| note("C4", 4, &format!(r#"<tie type="{ty}"/>"#));
    let chord = tied("start") + &in_chord(&tied("stop"));
    assert!(arcs(&bars(&[&chord, &c, &c])).is_empty());
}

#[test]
fn jianpu_drops_ties_into_a_hidden_voice() {
    let tie = |voice, ty| format!(r#"<tie type="{ty}"/><voice>{voice}</voice>"#);
    let last = note("D4", 4, "<voice>1</voice>");
    let score = part(&measures(&[
        &note("C4", 4, &tie(1, "start")),
        &format!("{last}{BACK}{}", note("C4", 4, &tie(2, "stop"))),
        &last,
    ]));
    assert_eq!(arcs(&score.excerpt(58., 1)).len(), 2);
    assert!(arcs(&score.excerpt_with(58., 1, &view(NotationMode::Jianpu))).is_empty());
}

#[test]
fn a_line_without_a_stop_ends_with_its_bar() {
    let wedge = direction(r#"<wedge type="crescendo"/>"#);
    let c = note("C4", 4, "");
    let p = bars(&[&format!("{wedge}{c}"), &c, &c]);
    assert_eq!(strokes(&p).filter(|s| s.1 * s.2 != 0.).count(), 2);
}

#[test]
fn a_rest_that_fills_its_bar_is_a_whole_rest() {
    for beats in [1, 2, 3, 6] {
        let p = bars(&[&format!(
            "<attributes><time><beats>{beats}</beats><beat-type>4</beat-type></time></attributes>
            <note><rest/><duration>{beats}</duration></note>"
        )]);
        assert_eq!(glyphs(&p, 0xe4e3).count(), 1, "{beats}");
    }
}

#[test]
fn beams_pass_over_rests_and_barlines() {
    let (begin, end) = ("<beam>begin</beam>", "<beam>end</beam>");
    let (begin, end) = (valued("eighth", begin), valued("eighth", end));
    let rest = "<note><rest/><duration>1</duration><type>eighth</type></note>";
    for bodies in [&[&*format!("{begin}{rest}{end}")][..], &[&begin, &end]] {
        let p = part(&measures(bodies)).excerpt(58., 2);
        assert!(strokes(&p).any(|(_, dx, _, w)| dx > 1. && w > 0.4));
        assert_eq!(glyphs(&p, 0xe240).chain(glyphs(&p, 0xe241)).count(), 0);
    }
}

#[test]
fn a_second_offsets_whole_notes_by_their_own_width() {
    let p = bars(&[&(note("C4", 4, "") + &in_chord(&note("D4", 4, "")))]);
    let heads: Vec<_> = glyphs(&p, 0xe0a2).map(Item::bounds).collect();
    assert!(heads[0][2] <= heads[1][0] + 0.2);
}

#[test]
fn text_keeps_every_part() {
    let harmony = "<harmony><root><root-step>C</root-step></root><kind>dominant</kind>
        <degree><degree-value>9</degree-value><degree-alter>-1</degree-alter><degree-type>add</degree-type></degree></harmony>";
    let dynamics = direction("<dynamics><other-dynamics>più</other-dynamics><f/></dynamics>");
    let lyric = "<lyric><text>a</text><elision> </elision><text>mo</text></lyric>";
    let p = bars(&[&format!("{harmony}{dynamics}{}", note("C4", 4, lyric))]);
    let svg = p.svg();
    for text in ["C7(♭9)", "più", "a mo"] {
        assert!(svg.contains(text), "{text}");
    }
    assert_eq!(glyphs(&p, 0xe522).count(), 1);
}

#[test]
fn a_clef_without_a_line_takes_its_usual_one() {
    let p = bars(&[&format!("{BASS}{}", note("F3", 4, ""))]);
    assert_eq!(heights(&p, 0xe0a2), [1.]);
}

#[test]
fn a_two_bar_repeat_prints_once() {
    let style = r#"<attributes><measure-style><measure-repeat type="start">2</measure-repeat></measure-style></attributes>"#;
    let rest = r#"<note><rest measure="yes"/><duration>4</duration></note>"#;
    let p = bars(&[&format!("{style}{rest}"), rest]);
    assert_eq!(glyphs(&p, 0xe501).count(), 1);
}

#[test]
fn a_two_note_tremolo_joins_its_notes() {
    let tremolo = |ty| {
        format!(r#"<notations><ornaments><tremolo type="{ty}">3</tremolo></ornaments></notations>"#)
    };
    let (a, b) = (
        note("C4", 2, &tremolo("start")),
        note("C6", 2, &tremolo("stop")),
    );
    let p = bars(&[&(a + &b)]);
    let strokes = strokes(&p).filter(|(_, dx, dy, w)| *dx > 1. && dy.abs() < 1. && *w > 0.4);
    assert_eq!(strokes.count(), 3);
}

// Horizontal lines outside the staff.
fn lines(p: &Page) -> Vec<(f32, f32)> {
    let outside = |y| p.bars.iter().all(|b| y < b.y || y > b.y + b.height);
    let lines = strokes(p).filter(|s| s.2 == 0. && outside(s.0.y));
    lines.map(|s| (s.0.x, s.1)).collect()
}

#[test]
fn later_systems_show_their_bar_number() {
    let c = note("C5", 4, "");
    let numbered = |i, extra| format!(r#"<measure number="{i}"{extra}>{c}</measure>"#);
    let last = numbered(9, r#" implicit="yes""#);
    let p = part(&[numbered(7, ""), numbered(8, ""), last].concat()).excerpt(58., 1);
    let numbers: Vec<_> = texts(&p).iter().map(|t| t.0).collect();
    assert_eq!(numbers, ["8"]);
}

#[test]
fn a_held_syllable_has_a_line_to_its_last_note() {
    let sung = |text| note("C5", 1, &format!("<lyric>{text}</lyric>"));
    let c = note("C5", 1, "");
    let held = sung("<text>ah</text><extend/>");
    let rest = "<note><rest/><duration>1</duration><type>quarter</type></note>";
    for (after, held_notes) in [
        (format!("{c}{c}{}", sung("<text>oh</text>")), 2),
        (format!("{c}{rest}{c}"), 1),
        (format!("{rest}{c}{c}"), 0),
    ] {
        let p = bars(&[&format!("{held}{after}")]);
        let heads: Vec<_> = glyphs(&p, 0xe0a4).map(|i| i.x).collect();
        let lines = lines(&p);
        assert_eq!(lines.len(), held_notes.min(1), "{after}");
        if let [(x, dx)] = lines[..] {
            assert!((x + dx - heads[held_notes]).abs() < 1.5, "{after}");
        }
    }
}

#[test]
fn a_line_continues_its_words() {
    let c = note("C5", 4, "");
    let solid = r#"<bracket type="start" line-end="none" line-type="solid"/>"#;
    for (line, stop, many) in [
        (
            r#"<dashes type="start"/>"#,
            r#"<dashes type="stop"/>"#,
            true,
        ),
        (solid, r#"<bracket type="stop" line-end="down"/>"#, false),
    ] {
        let start = direction(&format!("<words>cresc.</words>|{line}"));
        let p = bars(&[&(start + &c), &c, &(direction(stop) + &c)]);
        assert_eq!(p.svg().matches("cresc.").count(), 1);
        assert_eq!(lines(&p).len() > 5, many);
        let above = p.bars[1].y + 4.0..p.bars[2].y;
        let hooks = strokes(&p).filter(|s| s.1 == 0. && above.contains(&s.0.y));
        assert_eq!(hooks.count(), usize::from(!many));
    }
}

#[test]
fn brackets_join_groups_of_parts() {
    let page = |barline| {
        let [a, b, c] = ["A", "B", "C"].map(|id| format!(r#"<score-part id="{id}"/>"#));
        let body = measures(&[&note("C5", 4, "")]);
        let parts = ["A", "B", "C"].map(|id| format!(r#"<part id="{id}">{body}</part>"#));
        let xml = format!(
            r#"<score-partwise><part-list><part-group type="start"><group-symbol>bracket</group-symbol>
            <group-barline>{barline}</group-barline></part-group>{a}{b}<part-group type="stop"/>{c}</part-list>{}</score-partwise>"#,
            parts.concat()
        );
        Score::parse(&xml).unwrap().excerpt(58., 1)
    };
    let (apart, joined) = (page("no"), page("yes"));
    assert_eq!(glyphs(&apart, 0xe003).count(), 1);
    assert_eq!(glyphs(&apart, 0xe004).count(), 1);
    assert!(joined.items.len() > apart.items.len());
}

#[test]
fn cue_notes_are_small() {
    let c = note("C5", 1, "");
    let cue = c.replace("<note>", "<note><cue/>");
    let sized = c.replace("<type>", r#"<type size="cue">"#);
    let p = bars(&[&format!("{c}{cue}{sized}")]);
    let widths = glyphs(&p, 0xe0a4).map(|i| i.bounds()[2] - i.x);
    let widths: Vec<_> = widths.collect();
    assert!(widths[1] < 0.9 * widths[0] && (widths[1] - widths[2]).abs() < 1e-4);
}

#[test]
fn a_slide_draws_a_line_between_notes() {
    let slide = |ty| format!(r#"<notations><slide type="{ty}"/></notations>"#);
    let p = bars(&[&(note("C5", 2, &slide("start")) + &note("G5", 2, &slide("stop")))]);
    assert_eq!(strokes(&p).filter(|s| s.1 * s.2 < 0.).count(), 1);
}

#[test]
fn the_first_page_ends_with_the_copyright() {
    let head = r#"<identification><creator type="lyricist">A Poet</creator>
        <rights>© 2026</rights></identification>"#;
    let p = &score(head, &measures(&[&note("C5", 4, "")])).layout(60., 80.)[0];
    assert!(find(p, "Words: A Poet").y < p.bars[0].y);
    assert!(find(p, "© 2026").y > p.bars[0].y + p.bars[0].height);
}

#[test]
fn the_page_heading_outranks_the_metadata() {
    let work = "<work><work-title>Title</work-title></work>
        <movement-title>Adagio</movement-title>";
    let credit = |kind: &str, place: &str, size, text: &str| {
        format!(
            r#"<credit>{kind}<credit-words justify="{place}" font-size="{size}">{text}</credit-words></credit>"#
        )
    };
    let typed = credit("<credit-type>title</credit-type>", "", 9, "Sonata");
    // Without labels, the largest centered line is the title.
    let placed = credit("", "center", 12, "Op. 1")
        + &credit("", "center", 24, "Sonata")
        + &credit("", "right", 12, "A Composer");
    for (head, title, subtitle, composer) in [
        (work, "Title", "Adagio", ""),
        (&format!("{work}{typed}"), "Sonata", "Adagio", ""),
        (&placed, "Sonata", "Op. 1", "A Composer"),
    ] {
        let s = score(head, "<measure/>");
        assert_eq!(
            [s.title, s.subtitle, s.composer],
            [title, subtitle, composer]
        );
    }
}

#[test]
fn words_keep_their_style_and_rehearsal_marks_their_box() {
    let words = r#"<words font-weight="bold">Allegro</words>
        <words font-style="italic">ma non troppo</words><words>(fast)</words>"#;
    let p = bars(&[&direction(words)]);
    let found: Vec<_> = texts(&p).iter().map(|t| (t.0, t.1)).collect();
    for style in [
        ("Allegro", "bold"),
        ("ma non troppo", "italic"),
        ("(fast)", ""),
    ] {
        assert!(found.contains(&style));
    }
    let mark = |extra| bars(&[&direction(&format!("<rehearsal{extra}>A</rehearsal>"))]);
    assert!(mark("").items.len() > mark(r#" enclosure="none""#).items.len());
}

#[test]
fn pedals_print_the_signs_or_the_line_in_the_file() {
    let pedal = |ty, line| direction(&format!(r#"<pedal type="{ty}" line="{line}"/>"#));
    let c = note("C5", 2, "");
    for (line, signs, rules) in [("no", 1, 0), ("yes", 0, 1)] {
        let (start, stop) = (pedal("start", line), pedal("stop", line));
        let p = bars(&[&format!("{start}{c}{stop}{c}")]);
        for code in [0xe650, 0xe655] {
            assert_eq!(glyphs(&p, code).count(), signs);
        }
        assert_eq!(lines(&p).len(), rules);
    }
    // A sign and a line that start together are one mark.
    let (sign, line, stop) = (
        pedal("start", "no"),
        pedal("start", "yes"),
        pedal("stop", "yes"),
    );
    let p = bars(&[&format!("{sign}{line}{c}{stop}")]);
    let sign = glyphs(&p, 0xe650).next().unwrap().bounds();
    let [l, t, r, b] = sign;
    let touches = |[x, y, u, v]: [f32; 4]| x < r && u > l && y < b && v > t;
    assert!(!strokes(&p).any(|s| touches(s.0.bounds())));
}

#[test]
fn hyphens_stand_between_syllables() {
    let sung = |syllabic, text| {
        let lyric = format!("<syllabic>{syllabic}</syllabic><text>{text}</text>");
        note("C5", 2, &format!("<lyric>{lyric}</lyric>"))
    };
    let p = bars(&[&(sung("begin", "la") + &sung("end", "mb"))]);
    let hyphens = lines(&p);
    let (la, mb) = (find(&p, "la").bounds(), find(&p, "mb").bounds());
    let ((first, _), (last, dx)) = (hyphens[0], hyphens[hyphens.len() - 1]);
    let (before, after) = (first - la[2], mb[0] - last - dx);
    assert!((before - after).abs() < 0.01);
    // Whole words stand a word space apart.
    let p = bars(&[&sung("single", "strength").repeat(20)]);
    let words = texts(&p).into_iter().filter(|t| t.1 == "verse");
    let words = Vec::from_iter(words.map(|t| (t.2.y, t.2.bounds())));
    for w in words.windows(2).filter(|w| w[0].0 == w[1].0) {
        assert!(w[1].1[0] - w[0].1[2] > 0.54);
    }
}

#[test]
fn a_meter_stands_clear_of_an_opening_repeat() {
    let time = "<attributes><time><beats>6</beats><beat-type>8</beat-type></time></attributes>";
    let repeat = r#"<barline location="left"><repeat direction="forward"/></barline>"#;
    let p = bars(&[&format!("{repeat}{time}{}", note("C5", 1, ""))]);
    let six = glyphs(&p, 0xe086).next().unwrap().bounds();
    let mut strokes = strokes(&p)
        .map(|s| s.0.bounds())
        .filter(|b| b[3] - b[1] > 3.9);
    assert!(strokes.all(|b| b[2] < six[0] || b[0] > six[2] + 0.1));
}

#[test]
fn tuplets_accidentals_and_heads_have_their_brackets() {
    let tuplet = |extra: &str| {
        let third = |end: &str| {
            let ratio = "<time-modification><actual-notes>3</actual-notes>
                <normal-notes>2</normal-notes></time-modification>";
            note("C5", 1, &format!("{ratio}<notations>{end}</notations>"))
        };
        let start = third(&format!(r#"<tuplet type="start"{extra}/>"#));
        bars(&[&[start, third(""), third(r#"<tuplet type="stop"/>"#)].concat()])
    };
    let (open, ruled) = (tuplet(r#" bracket="no""#), tuplet(r#" show-number="both""#));
    assert_eq!((lines(&open).len(), lines(&ruled).len()), (0, 2));
    find(&ruled, "3:2");
    let sharp = r#"<accidental parentheses="yes">sharp</accidental>"#;
    let head = r#"<notehead parentheses="yes">normal</notehead>"#;
    for (tag, inside) in [(sharp, 0xe262), (head, 0xe0a2)] {
        let p = bars(&[&note("C5", 4, tag)]);
        let x = |code| glyphs(&p, code).next().unwrap().bounds();
        let (left, ink, right) = (x(0xe26a), x(inside), x(0xe26b));
        assert!(left[2] < ink[0] && ink[2] < right[0]);
    }
    let p = bars(&[&note("C5", 2, "<notehead>none</notehead>")]);
    assert_eq!(glyphs(&p, 0xe0a3).count(), 0);
}

#[test]
fn the_files_own_breaks_are_optional() {
    let body = |print| format!("<print {print}/>{}", note("C5", 4, ""));
    let bodies = ["", r#"new-system="yes""#, r#"new-page="yes""#].map(body);
    let score = part(&measures(&bodies.each_ref().map(|b| &**b)));
    let mut options = view(NotationMode::Standard);
    for (breaks, systems) in [(false, &[1][..]), (true, &[2, 1])] {
        options.breaks = breaks;
        let pages = score.layout_with(100., 140., &options);
        assert!(
            pages
                .iter()
                .map(|p| p.systems.len())
                .eq(systems.iter().copied())
        );
    }
}

#[test]
fn a_note_keeps_its_color_and_a_trill_its_line() {
    let red = note("C5", 4, "").replacen("<note>", r##"<note color="#FF0000">"##, 1);
    assert!(bars(&[&red]).svg().contains(r##"fill="#ff0000""##));
    let wave = r#"<notations><ornaments><trill-mark/><wavy-line type="start"/>
        <wavy-line type="stop"/></ornaments></notations>"#;
    let (plain, trill) = (bars(&[&note("C5", 4, "")]), bars(&[&note("C5", 4, wave)]));
    assert_eq!(glyphs(&trill, 0xe566).count(), 1);
    assert!(trill.items.len() > plain.items.len() + 1);
}

#[test]
fn clef_and_key_changes_stay_on_the_line() {
    let change = |key: i8, sign: &str| {
        let clef = format!("<clef><sign>{sign}</sign></clef>");
        let key = format!("<key><fifths>{key}</fifths></key>");
        format!("<attributes>{key}{clef}</attributes>{}", note("C5", 4, ""))
    };
    let p = part(&measures(&[&change(-3, "G"), &change(0, "F")])).excerpt(100., 2);
    // The new clef precedes the barline, and naturals cancel the old key after it.
    let [left, right] = &p.bars[..] else { panic!() };
    assert_eq!((left.system, right.system), (0, 0));
    assert!(glyphs(&p, 0xe062).next().unwrap().bounds()[2] < right.x);
    assert_eq!(glyphs(&p, 0xe261).count(), 3);
}

#[test]
fn a_rest_clears_the_stem_of_the_other_voice() {
    let back = "<backup><duration>1</duration></backup>";
    for pitch in ["D4", "D3"] {
        let low = note(pitch, 1, "<voice>1</voice><stem>up</stem>");
        let rest = "<note><rest/><duration>1</duration><voice>2</voice><type>quarter</type></note>";
        let p = bars(&[&format!("{low}{back}{rest}")]);
        let head = glyphs(&p, 0xe0a4).next().unwrap().bounds();
        assert!(glyphs(&p, 0xe4e5).next().unwrap().bounds()[1] > head[3]);
    }
}

#[test]
fn two_voices_share_a_head_that_looks_the_same() {
    let columns = |lower: &str| {
        let upper = note("C5", 2, "<voice>1</voice><stem>up</stem>");
        let back = "<backup><duration>2</duration></backup>";
        let p = bars(&[&format!("{upper}{back}{lower}")]);
        let heads = [0xe0a3, 0xe0a4].map(|c| Vec::from_iter(glyphs(&p, c).map(|i| i.x)));
        let mut heads = heads.concat();
        heads.sort_by(f32::total_cmp);
        heads.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        heads.len()
    };
    let down = "<voice>2</voice><stem>down</stem>";
    assert_eq!(columns(&note("C5", 2, down)), 1);
    assert_eq!(columns(&note("C5", 1, down)), 2);
}

#[test]
fn a_held_word_line_stops_before_the_next_word() {
    let word = |text| format!("<lyric><text>{text}</text>");
    let held = note("C5", 1, &(word("das") + "<extend/></lyric>"));
    let next = note("C5", 1, &(word("strengths") + "</lyric>"));
    // The bar is too long for its line, so nothing stretches it.
    let p = bars(&[&[&held, &note("D5", 1, "").repeat(6), &next]
        .map(String::as_str)
        .concat()
        .repeat(20)]);
    let words = texts(&p).into_iter().filter(|t| t.0 == "strengths");
    let words = Vec::from_iter(words.map(|t| t.2.bounds()));
    let held = Vec::from_iter(strokes(&p).filter(|s| s.2 == 0. && s.3 == 0.13));
    assert!(!held.is_empty());
    for (line, dx, ..) in held {
        assert!(
            !words
                .iter()
                .any(|w| line.x < w[2] && line.x + dx > w[0] - 0.4)
        );
    }
}

#[test]
fn a_flag_clears_the_barline() {
    // The bar is too long for its line, so nothing stretches it.
    let flag = note("C5", 1, "<stem>up</stem>").replace("quarter", "16th");
    let p = bars(&[&flag.repeat(80)]);
    let flag = glyphs(&p, 0xe242).last().unwrap().bounds();
    let lines = strokes(&p).map(|s| s.0.bounds());
    let last = lines.filter(|b| b[3] - b[1] > 3.9).map(|b| b[0]);
    assert!(last.fold(0., f32::max) > flag[2] + 0.1);
}

#[test]
fn a_clef_change_clears_the_signs_beside_it() {
    let clef = "<attributes><clef><sign>G</sign></clef></attributes>";
    let sharp = note("C4", 1, "<accidental>sharp</accidental>");
    let flag = note("C5", 1, "<stem>up</stem>").replace("quarter", "eighth");
    let bar = format!("{flag}{BASS}{flag}{clef}{sharp}");
    let p = part(&measures(&[&*bar; 12])).layout(100., 140.).remove(0);
    let ink = |code| Vec::from_iter(glyphs(&p, code).map(Item::bounds));
    let clefs = [ink(0xe050), ink(0xe062)].concat();
    let signs = [ink(0xe262), ink(0xe240)].concat();
    let touches = |a: &[f32; 4], b: &[f32; 4]| {
        a[0] < b[2] + 0.1 && b[0] < a[2] + 0.1 && a[1] < b[3] && b[1] < a[3]
    };
    assert!(!signs.is_empty() && clefs.len() > 12);
    assert!(!clefs.iter().any(|c| signs.iter().any(|s| touches(c, s))));
}

#[test]
fn slurs_clear_the_notes_between_their_ends() {
    let low = |ty| {
        let slur = format!(r#"<slur type="{ty}" placement="above"/>"#);
        note(
            "C5",
            1,
            &format!("<stem>down</stem><notations>{slur}</notations>"),
        )
    };
    let high = note("G5", 1, "<stem>down</stem>").repeat(2);
    let p = bars(&[&format!("{}{high}{}", low("start"), low("stop"))]);
    let [(slur, rise)] = arcs(&p)[..] else {
        panic!()
    };
    assert!(glyphs(&p, 0xe0a4).all(|h| slur.y + rise * 0.6 < h.bounds()[1]));
}

#[test]
fn a_whole_rest_before_other_notes_is_not_centered() {
    let rest = "<note><rest/><duration>4</duration><type>whole</type></note>";
    let p = bars(&[&format!("{rest}{}", note("C5", 4, ""))]);
    let x = |code| glyphs(&p, code).next().unwrap().bounds();
    assert!(x(0xe4e3)[2] < x(0xe0a2)[0]);
}

#[test]
fn verses_keep_their_lines() {
    let verse = |n| format!(r#"<lyric number="{n}"><text>Ay</text></lyric>"#);
    let both = note("C5", 2, &(verse(1) + &verse(2)));
    let p = bars(&[&(both + &note("C5", 2, &verse(2)))]);
    let y: Vec<_> = texts(&p).iter().map(|t| t.2.y).collect();
    assert!(y[0] < y[1]);
    assert_eq!(y[1], y[2]);
}

#[test]
fn an_ending_number_stays_above_the_notes() {
    let ending = r#"<barline location="left"><ending number="1" type="start"/></barline>"#;
    let p = bars(&[&format!("{ending}{}", note("C6", 4, ""))]);
    let head = glyphs(&p, 0xe0a2).next().unwrap().bounds();
    assert!(find(&p, "1").y < head[1].min(p.bars[0].y));
}

#[test]
fn articulations_stand_by_the_head_inside_slurs() {
    let g = |signs: &str| note("G4", 1, &format!("<notations>{signs}</notations>"));
    let dot = "<articulations><staccato/></articulations>";
    let start = g(&(dot.to_owned() + "<slur type='start' placement='below'/>"));
    let p = bars(&[&(start + &g("<slur type='stop'/>"))]);
    let head = glyphs(&p, 0xe0a4).next().unwrap();
    let [_, top, _, bottom] = glyphs(&p, 0xe4a2).next().unwrap().bounds();
    assert!(head.bounds()[3] < top && bottom < head.y + 2.);
    assert!(arcs(&p)[0].0.y > bottom);
    // The side in the file wins.
    let p = bars(&[&g(&dot.replace("/>", " placement='above'/>"))]);
    assert!(heights(&p, 0xe4a2)[0] < heights(&p, 0xe0a4)[0]);
}

#[test]
fn signs_on_one_note_stack_outside_its_slur() {
    let e = |signs: &str| note("E5", 1, &format!("<notations>{signs}</notations>"));
    let signs = "<ornaments><mordent/><turn/></ornaments><fermata/>";
    let start = e(&(signs.to_owned() + "<slur type='start' placement='above'/>"));
    let p = bars(&[&(start + &e("<slur type='stop'/>"))]);
    let boxes = [0xe567, 0xe56d, 0xe4c0].map(|c| glyphs(&p, c).next().unwrap().bounds());
    assert!(boxes.windows(2).all(|b| b[1][3] < b[0][1]));
    assert!(boxes[0][3] < arcs(&p)[0].0.y);
}

#[test]
fn stems_reach_the_middle_line() {
    let p = bars(&[&(note("C3", 1, "") + &note("C7", 1, ""))]);
    let middle = p.bars[0].y + p.bars[0].height / 2.;
    let stems = strokes(&p).filter(|s| s.1 == 0. && s.2.abs() > 4.5);
    let tips: Vec<_> = stems.map(|s| s.0.y + s.2 - middle).collect();
    assert_eq!(tips.len(), 2);
    assert!(tips.iter().all(|t| t.abs() < 0.01));
}

#[test]
fn full_pages_spread_their_systems() {
    let bar = note("C5", 4, "");
    let layout = |bars| part(&measures(&vec![&bar[..]; bars])).layout(100., 140.);
    let gap = |p: &Page| p.systems[1].0 - p.systems[0].1;
    let pages = layout(900);
    let end = pages[0].systems.last().unwrap().1;
    assert!((138.9..=139.01).contains(&end));
    // Printers cannot reach the edge of the paper.
    assert!(pages[1..].iter().all(|p| p.systems[0].0 >= 1.5));
    // A short last page is no looser.
    assert!(pages.len() > 1 && gap(pages.last().unwrap()) <= gap(&pages[0]) + 0.01);
}

#[test]
fn a_rest_stands_clear_of_the_beam_over_it() {
    let end = |kind| valued("16th", &format!("<stem>up</stem><beam>{kind}</beam>"));
    let rest = "<note><rest/><duration>1</duration><type>16th</type></note>";
    let height = |notes: &str| heights(&bars(&[notes]), 0xe4e7)[0];
    let beamed = [&end("begin"), rest, &end("end")].concat();
    assert!(height(&beamed) > height(rest));
}

#[test]
fn a_small_line_clears_a_large_title() {
    let mut score = part(&measures(&[&note("C5", 4, "")]));
    (score.title, score.tuning) = ("Gypsy".into(), "Capo 2".into());
    let p = &score.layout(100., 140.)[0];
    assert!(find(p, "Gypsy").bounds()[3] <= find(p, "Capo 2").bounds()[1]);
}

#[test]
fn a_tall_brace_stays_off_the_staves() {
    let low = note("C2", 4, "<staff>1</staff>");
    let high = note("C7", 4, "<staff>2</staff>");
    let p = bars(&[&[GRAND, &low, BACK, &high].concat()]);
    let [_, top, right, bottom] = glyphs(&p, 0xe000).next().unwrap().bounds();
    assert!(bottom - top > 24. && right < p.bars[0].x);
}

#[test]
fn words_leave_the_middle_of_their_note_only_when_crowded() {
    let sing = |word: &str| note("C5", 1, &format!("<lyric><text>{word}</text></lyric>"));
    let page = |words: [&str; 4]| bars(&[&words.map(sing).concat()]);
    let off = |page: &Page, word: &str| {
        let [left, _, right, _] = find(page, word).bounds();
        let heads = glyphs(page, 0xe0a4)
            .map(|i| i.bounds())
            .map(|b| (b[0] + b[2]) / 2.);
        let middle = (left + right) / 2.;
        heads.map(|x| (x - middle).abs()).fold(f32::MAX, f32::min)
    };
    let calm = page(["a", "b", "c", "d"]);
    assert!(["a", "b", "c", "d"].iter().all(|w| off(&calm, w) < 0.01));
    let crowded = page(["a", "strengths", "b", "c"]);
    assert!(off(&crowded, "strengths") < 1.);
    let ends = ["a", "strengths", "b", "c"].map(|w| find(&crowded, w).bounds());
    assert!(ends.windows(2).all(|w| w[0][2] < w[1][0]));
}

#[test]
fn an_accidental_tucks_over_a_note_far_below() {
    let gap = |low: &str| {
        let sharp = "<accidental>sharp</accidental>";
        let (low, high) = (note(low, 1, ""), note("F5", 1, sharp));
        let bar = [&low, &high, &low, &high].map(String::as_str).concat();
        let page = part(&measures(&[&bar[..]; 12]))
            .layout(100., 140.)
            .remove(0);
        let sign = glyphs(&page, 0xe262).next().unwrap().bounds();
        let head = glyphs(&page, 0xe0a4).next().unwrap().bounds();
        sign[0] - head[2]
    };
    assert!(gap("E5") > 0.1);
    assert!(gap("C4") < gap("E5"));
}

#[test]
fn a_stem_never_runs_through_another_voice() {
    let voice = |pitch: &str, stem: &str, dot: &str, voice: u8| {
        note(
            pitch,
            2,
            &format!("<voice>{voice}</voice>{dot}<stem>{stem}</stem>"),
        )
    };
    let back = "<backup><duration>2</duration></backup>";
    let apart = |up: &str, down: &str, dot| {
        let body = [&voice(up, "up", "", 1), back, &voice(down, "down", dot, 2)].concat();
        let page = bars(&[&body]);
        let x: Vec<f32> = glyphs(&page, 0xe0a3).map(|i| i.x).collect();
        x[0] - x[1]
    };
    assert_eq!(apart("C5", "E4", ""), 0.);
    assert!(apart("E4", "C5", "") > 1.);
    // The dotted voice goes to the right, to keep its dot beside it.
    assert!(apart("E4", "C5", "<dot/>") < -1.);
}

#[test]
fn a_page_shares_its_free_height_among_the_staves() {
    let bar = note("C5", 4, "");
    let part = |n| format!("<part>{}</part>", measures(&vec![&bar[..]; n]));
    let layout = |n| {
        let xml = format!("<score-partwise>{}{}</score-partwise>", part(n), part(n));
        Score::parse(&xml).unwrap().layout(100., 140.)
    };
    let pages = layout(300);
    assert!(pages.len() > 1);
    for page in pages.iter().chain(&layout(9)) {
        assert!(page.bars[0].height > 11.);
        assert!(page.systems.last().unwrap().1 <= 139.01);
        assert!(page.systems.windows(2).all(|s| s[0].1 < s[1].0));
    }
}

#[test]
fn curves_between_spread_staves_stay_on_the_page() {
    let slur = |pitch, ty, staff| {
        let slur = format!(r#"<notations><slur type="{ty}"/></notations>"#);
        note(pitch, 4, &format!("<staff>{staff}</staff>{slur}"))
    };
    let rest = note("C5", 4, "<staff>1</staff>");
    let (high, low) = (slur("C7", "start", 1), slur("C3", "stop", 2));
    let first = [GRAND, &high].concat();
    let bodies = [&[&first[..]], &vec![&rest[..]; 398][..], &[&low]].concat();
    let pages = part(&measures(&bodies)).layout(100., 140.);
    assert!(pages.len() > 1);
    for page in &pages {
        let clear = |i: &Item| i.bounds()[1] >= 0. && i.bounds()[3] <= page.height;
        assert!(page.items.iter().all(clear));
    }
}

#[test]
fn a_repeated_tempo_mark_prints_once() {
    let tempo = "<metronome><beat-unit>quarter</beat-unit><per-minute>70</per-minute></metronome>";
    let page = bars(&[&[&direction(tempo).repeat(3), &note("C5", 4, "")[..]].concat()]);
    assert_eq!(
        texts(&page).iter().filter(|t| t.0.contains("70")).count(),
        1
    );
}

const COMMON: &str =
    "<attributes><time><beats>4</beats><beat-type>4</beat-type></time>STYLE</attributes>";

#[test]
fn signs_for_whole_bars_clear_the_meter_and_repeats() {
    let rest = r#"<note><rest measure="yes"/><duration>4</duration></note>"#;
    let end = r#"<barline location="right"><repeat direction="backward"/></barline>"#;
    let page = |style: &str| {
        let style = COMMON.replace("STYLE", &format!("<measure-style>{style}</measure-style>"));
        let first = format!(r#"<barline><repeat direction="forward"/></barline>{style}{rest}"#);
        part(&measures(&[&first, &format!("{rest}{end}")]))
            .layout(100., 140.)
            .remove(0)
    };
    // Dots of the two repeat signs, which stand inside the meter and the last barline.
    let dots = |p: &Page| {
        let dots = p.items.iter().filter(|i| matches!(i.shape, Shape::Dot));
        let xs: Vec<_> = dots.map(|i| i.x).collect();
        (xs[0], xs[xs.len() - 1])
    };
    let p = page("<multiple-rest>2</multiple-rest>");
    let (bar, run, ..) = strokes(&p).find(|s| s.3 > 0.9 && s.1 > 1.).unwrap();
    assert!(run >= 4. && bar.x > dots(&p).0 && bar.x + run < dots(&p).1);
    for (length, code) in [(1, 0xe500), (2, 0xe501)] {
        let p = page(&format!(
            r#"<measure-repeat type="start">{length}</measure-repeat>"#
        ));
        for [left, _, right, _] in glyphs(&p, code).map(Item::bounds) {
            assert!(left > dots(&p).0 && right < dots(&p).1);
        }
    }
}

#[test]
fn octave_lines_stop_at_their_last_note() {
    let c = note("C5", 1, "");
    let shift = |ty| direction(&format!(r#"<octave-shift type="{ty}"/>"#));
    let first = format!("{}{c}{c}{}{c}{c}", shift("down"), shift("stop"));
    let p = bars(&[&first]);
    let heads: Vec<_> = glyphs(&p, 0xe0a4).map(Item::bounds).collect();
    let hook = strokes(&p).find(|s| s.1 == 0. && s.0.y < heads[0][1] && s.2 < 1.);
    let x = hook.unwrap().0.x;
    assert!((x - heads[1][2]).abs() < 0.01, "{x} {heads:?}");
    // A stop at the start of a line has nothing left to cover.
    let p = bars(&[&(shift("down") + &c), &(shift("stop") + &c)]);
    assert_eq!(p.svg().matches("8va").count(), 1);
}

#[test]
fn dashes_follow_words_in_a_direction_of_their_own() {
    let words = direction("<words>cresc.</words>");
    let dashes = |ty| direction(&format!(r#"<dashes type="{ty}"/>"#));
    let c = note("C5", 4, "");
    let p = bars(&[&format!("{words}{}{c}{}", dashes("start"), dashes("stop"))]);
    let word = find(&p, "cresc.").bounds();
    let dash = strokes(&p).filter(|s| s.0.y < p.bars[0].y);
    let ys: Vec<_> = dash.map(|s| (s.0.x, s.0.y)).collect();
    assert!(ys.len() > 2);
    assert!(
        ys.iter()
            .all(|d| d.0 > word[2] && d.1 > word[1] && d.1 < word[3])
    );
}

#[test]
fn tremolo_strokes_clear_heads_flags_and_meters() {
    let tremolo = |n| {
        format!(
            r#"<notations><ornaments><tremolo type="single">{n}</tremolo></ornaments></notations>"#
        )
    };
    for pitch in ["F4", "D5"] {
        for value in ["whole", "quarter", "eighth", "16th"] {
            for n in 1..=4 {
                let body = note(pitch, 1, &tremolo(n)).replace("quarter", value);
                let p = bars(&[&(COMMON.replace("STYLE", "") + &body)]);
                let slants: Vec<_> = strokes(&p).filter(|s| s.1 > 1. && s.2 < -0.1).collect();
                assert_eq!(slants.len(), n);
                let signs = [0xe0a2, 0xe0a4, 0xe084, 0xe240, 0xe241, 0xe242, 0xe243];
                for [l, t, r, b] in signs.iter().flat_map(|&c| glyphs(&p, c)).map(Item::bounds) {
                    for [x, y, u, v] in slants.iter().map(|s| s.0.bounds()) {
                        assert!(x >= r || u <= l || y >= b || v <= t, "{pitch} {value} {n}");
                    }
                }
            }
        }
    }
}

#[test]
fn boxed_and_colored_words_keep_their_look() {
    let page = |attribute: &str| {
        let words = direction(&format!("<words {attribute}>dolce</words>"));
        bars(&[&(words + &note("C5", 4, ""))])
    };
    let lines = |attribute| strokes(&page(attribute)).count();
    let plain = lines("");
    assert_eq!(lines(r#"enclosure="rectangle""#), plain + 4);
    assert!(lines(r#"enclosure="circle""#) > plain + 8);
    assert!(
        page(r##"color="#C00000""##)
            .svg()
            .contains(r##"fill="#c00000""##)
    );
}

#[test]
fn feathered_beams_meet_at_one_end() {
    let page = |fan: &str| {
        let note = |k: usize| {
            let beam = ["begin", "continue", "continue", "end"][k];
            let beams = [1, 2, 3].map(|i| format!(r#"<beam number="{i}" {fan}>{beam}</beam>"#));
            valued("32nd", &beams.concat())
        };
        bars(&[&(0..4).map(note).collect::<String>()])
    };
    // How far apart the outer beams start and end.
    let spread = |p: &Page| {
        let beams: Vec<_> = strokes(p).filter(|s| s.1 > 1. && s.3 > 0.5).collect();
        let reach = |ys: Vec<f32>| {
            let least = ys.iter().copied().fold(f32::MAX, f32::min);
            ys.into_iter().fold(f32::MIN, f32::max) - least
        };
        let first = beams[..3].iter().map(|s| s.0.y).collect();
        let last = beams[beams.len() - 3..]
            .iter()
            .map(|s| s.0.y + s.2)
            .collect();
        (reach(first), reach(last))
    };
    let (even, end) = spread(&page(""));
    assert!(even > 1. && (even - end).abs() < 0.01);
    let (start, end) = spread(&page(r#"fan="accel""#));
    assert!(start < 0.01 && (end - even).abs() < 0.01);
    let (start, end) = spread(&page(r#"fan="rit""#));
    assert!((start - even).abs() < 0.01 && end < 0.01);
}

#[test]
fn rare_directions_and_techniques_are_drawn() {
    let c = note("C5", 4, "");
    let blank = bars(&[&c]).items.len();
    for sign in [
        "<damp/>",
        "<damp-all/>",
        "<eyeglasses/>",
        "<symbol>coda</symbol>",
        "<other-direction>x</other-direction>",
        r#"<string-mute type="on"/>"#,
        r#"<staff-divide type="down"/>"#,
        r#"<scordatura><accord string="6"><tuning-step>D</tuning-step></accord></scordatura>"#,
        "<percussion><membrane>snare drum</membrane></percussion>",
        "<accordion-registration><accordion-high/></accordion-registration>",
        r#"<principal-voice type="start" symbol="Hauptstimme"/>"#,
    ] {
        assert!(
            bars(&[&(direction(sign) + &c)]).items.len() > blank,
            "{sign}"
        );
    }
    for sign in [
        "<fermata>angled</fermata>",
        "<fermata>square</fermata>",
        "<technical><hole><hole-closed>half</hole-closed></hole></technical>",
        "<technical><arrow><arrow-direction>up</arrow-direction></arrow></technical>",
        "<technical><handbell>damp</handbell></technical>",
        "<technical><harmon-mute><harmon-closed>no</harmon-closed></harmon-mute></technical>",
        "<articulations><other-articulation>x</other-articulation></articulations>",
    ] {
        let c = note("C5", 4, &format!("<notations>{sign}</notations>"));
        assert!(bars(&[&c]).items.len() > blank, "{sign}");
    }
}

#[test]
fn swing_shows_its_note_groups() {
    let of = |kind: &str, more: &str| {
        format!("<metronome-note><metronome-type>{kind}</metronome-type>{more}</metronome-note>")
    };
    let beam = |s| of("eighth", &format!("<metronome-beam>{s}</metronome-beam>"));
    let triplet =
        r#"<metronome-tuplet type="stop"><actual-notes>3</actual-notes></metronome-tuplet>"#;
    let (long, short) = (of("quarter", ""), of("eighth", triplet));
    let relation = "<metronome-relation>equals</metronome-relation>";
    let swing = beam("begin") + &beam("end") + relation + &long + &short;
    let mark = direction(&format!("<metronome>{swing}</metronome>"));
    let p = bars(&[&(mark + &note("C5", 4, ""))]);
    for code in [0x266b, 0xeca5, 0xeca7] {
        assert_eq!(glyphs(&p, code).count(), 1, "{code:x}");
    }
    find(&p, "³");
}

#[test]
fn a_tempo_mark_stands_over_the_fingerings() {
    let tempo = direction(
        "<metronome><beat-unit>quarter</beat-unit><per-minute>80</per-minute></metronome>",
    );
    let finger = |n| {
        let mark = format!("<fingering>{n}</fingering>");
        note(
            "C5",
            2,
            &format!("<notations><technical>{mark}</technical></notations>"),
        )
    };
    let music = format!("{}{}", finger(3), finger(1));
    let plain = bars(&[&music]);
    let p = bars(&[&format!("{tempo}{music}")]);
    // The tempo mark moves neither fingering away from its note.
    let height = |p: &stand_engraver::Page, n: &str| p.bars[0].y - find(p, n).y;
    for n in ["3", "1"] {
        assert!((height(&p, n) - height(&plain, n)).abs() < 1e-4, "{n}");
    }
    let mark = texts(&p).iter().find(|t| t.0.contains("80")).unwrap().2;
    assert!(mark.y < find(&p, "3").y);
}
