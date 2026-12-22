mod common;
use common::{glyphs, part};
use stand_engraver::{Item, LayoutOptions, NotationMode, Page, Shape};

const BACK: &str = "<backup><duration>4</duration></backup>";

fn bars(measures: &[&str]) -> Page {
    let measures: String = measures
        .iter()
        .map(|m| format!("<measure><attributes><divisions>1</divisions></attributes>{m}</measure>"))
        .collect();
    part(&measures).excerpt(58., 1)
}

fn note(pitch: &str, duration: u8, extra: &str) -> String {
    let (step, rest) = pitch.split_at(1);
    let (alter, octave) = rest.split_at(rest.len() - 1);
    let alter = if alter == "#" { 1 } else { 0 };
    let value = ["", "quarter", "half", "", "whole"][usize::from(duration)];
    format!(
        "<note><pitch><step>{step}</step><alter>{alter}</alter><octave>{octave}</octave></pitch>
        <duration>{duration}</duration><type>{value}</type>{extra}</note>"
    )
}

fn arcs(p: &Page) -> Vec<&Item> {
    let arc = |i: &&Item| matches!(i.shape, Shape::Arc { .. });
    p.items.iter().filter(arc).collect()
}

fn heights(p: &Page, code: u16) -> Vec<f32> {
    let mut heads: Vec<_> = glyphs(p, code).collect();
    heads.sort_by(|a, b| a.x.total_cmp(&b.x));
    heads
        .iter()
        .map(|i| ((i.y - p.bars[0].y) * 2.).round() / 2.)
        .collect()
}

#[test]
fn clefs_and_octave_shifts_apply_by_time_across_voices() {
    let c = note("C5", 2, "");
    let clef = "<attributes><clef><sign>F</sign><line>4</line></clef></attributes>";
    let shift = |ty| direction(&format!(r#"<octave-shift type="{ty}"/>"#));
    let second = format!("{BACK}{c}{c}");
    let p = bars(&[&format!("{c}{clef}{c}{second}")]);
    let y = heights(&p, 0xe0a3);
    assert_eq!((y[0], y[2]), (y[1], y[3]));
    assert_eq!(y[2] - y[0], -6.);
    let (down, stop) = (shift("down"), shift("stop"));
    let p = bars(&[&format!("{c}{down}{c}{stop}{second}")]);
    let y = heights(&p, 0xe0a3);
    assert_eq!((y[0], y[2]), (y[1], y[3]));
    assert_eq!(y[2] - y[0], 3.5);
}

#[test]
fn accidentals_follow_time_not_file_order() {
    // The second voice has the earlier sharp, so the first voice needs no repeat.
    let first = format!("{}{}", note("G4", 2, ""), note("F#4", 2, ""));
    let second = format!("{BACK}{}{}", note("F#4", 1, ""), note("A4", 1, ""));
    let p = bars(&[&format!("{first}{second}")]);
    let sharp = glyphs(&p, 0xe262).next().unwrap();
    assert_eq!(glyphs(&p, 0xe262).count(), 1);
    assert!(glyphs(&p, 0xe0a3).any(|i| i.x > sharp.x + 3.));
    // A tied sharp needs no sign, but a later one does.
    let tie = |ty| format!(r#"<notations><tied type="{ty}"/></notations>"#);
    let later = format!("{}{}", note("F#4", 2, &tie("stop")), note("F#4", 2, ""));
    let p = bars(&[&note("F#4", 4, &tie("start")), &later]);
    assert_eq!(glyphs(&p, 0xe262).count(), 2);
}

#[test]
fn curves_pair_their_ends_or_disappear() {
    let slur =
        |ty, staff| format!(r#"<staff>{staff}</staff><notations><slur type="{ty}"/></notations>"#);
    let staves = "<attributes><staves>2</staves></attributes>";
    let across = format!(
        "{staves}{}{}",
        note("C4", 2, &slur("start", 2)),
        note("C5", 2, &slur("stop", 1))
    );
    let p = bars(&[&across]);
    let [arc] = arcs(&p)[..] else {
        panic!("one slur between staves")
    };
    assert!(matches!(arc.shape, Shape::Arc { dy, .. } if dy < -4.));
    let rest = note("C4", 4, "");
    let p = bars(&[&note("C4", 4, &slur("start", 1)), &rest, &rest]);
    assert!(arcs(&p).is_empty());
    // A tie never joins two heads of one chord.
    let tied = note("C4", 4, r#"<tie type="start"/>"#);
    let chord = note("C4", 4, r#"<tie type="stop"/>"#).replacen("<note>", "<note><chord/>", 1);
    let p = bars(&[&format!("{tied}{chord}"), &rest, &rest]);
    assert!(arcs(&p).is_empty());
}

#[test]
fn jianpu_drops_ties_into_a_hidden_voice() {
    let tie = |voice, ty| format!(r#"<tie type="{ty}"/><voice>{voice}</voice>"#);
    let first = note("C4", 4, &tie(1, "start"));
    let (hidden, last) = (
        note("C4", 4, &tie(2, "stop")),
        note("D4", 4, "<voice>1</voice>"),
    );
    let score = part(&format!(
        "<measure>{first}</measure><measure>{last}{BACK}{hidden}</measure><measure>{last}</measure>"
    ));
    let options = LayoutOptions {
        mode: NotationMode::Jianpu,
        ..Default::default()
    };
    assert_eq!(arcs(&score.excerpt(58., 1)).len(), 2);
    assert!(arcs(&score.excerpt_with(58., 1, &options)).is_empty());
}

#[test]
fn a_line_without_a_stop_ends_with_its_bar() {
    let wedge = direction(r#"<wedge type="crescendo"/>"#);
    let c = note("C4", 4, "");
    let p = bars(&[&format!("{wedge}{c}"), &c, &c]);
    let slanted = |i: &&Item| matches!(i.shape, Shape::Line { dx, dy, .. } if dx * dy != 0.);
    assert_eq!(p.items.iter().filter(slanted).count(), 2);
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
fn beams_pass_over_rests() {
    let eighth = |beam: &str, body: &str| {
        format!("<note>{body}<duration>1</duration><type>eighth</type>{beam}</note>")
    };
    let c = "<pitch><step>C</step><octave>5</octave></pitch>";
    let p = bars(&[&[
        eighth("<beam>begin</beam>", c),
        eighth("", "<rest/>"),
        eighth("<beam>end</beam>", c),
    ]
    .concat()]);
    let beam =
        |i: &&Item| matches!(i.shape, Shape::Line { dx, weight, .. } if dx > 1. && weight > 0.4);
    assert!(p.items.iter().any(|i| beam(&i)));
    assert_eq!(glyphs(&p, 0xe240).chain(glyphs(&p, 0xe241)).count(), 0);
}

#[test]
fn a_second_offsets_whole_notes_by_their_own_width() {
    let d = note("D4", 4, "").replacen("<note>", "<note><chord/>", 1);
    let p = bars(&[&format!("{}{d}", note("C4", 4, ""))]);
    let heads: Vec<_> = glyphs(&p, 0xe0a2).map(Item::bounds).collect();
    assert!(heads[0][2] <= heads[1][0] + 0.2);
}

#[test]
fn text_keeps_every_part() {
    let harmony = "<harmony><root><root-step>C</root-step></root><kind>dominant</kind>
        <degree><degree-value>9</degree-value><degree-alter>-1</degree-alter><degree-type>add</degree-type></degree></harmony>";
    let dynamics = "<direction><direction-type><dynamics><other-dynamics>più</other-dynamics><f/></dynamics></direction-type></direction>";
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
    let bass = "<attributes><clef><sign>F</sign></clef></attributes>".to_owned();
    assert_eq!(
        heights(&bars(&[&(bass + &note("F3", 4, ""))]), 0xe0a2),
        [1.]
    );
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
    let p = bars(&[&format!(
        "{}{}",
        note("C4", 2, &tremolo("start")),
        note("C6", 2, &tremolo("stop"))
    )]);
    let stroke = |i: &&Item| matches!(i.shape, Shape::Line { dx, dy, weight, .. } if dx > 1. && dy.abs() < 1. && weight > 0.4);
    assert_eq!(p.items.iter().filter(stroke).count(), 3);
}

fn direction(types: &str) -> String {
    let types = types.replace('|', "</direction-type><direction-type>");
    format!(r#"<direction placement="above"><direction-type>{types}</direction-type></direction>"#)
}

// Horizontal lines outside the staff.
fn lines(p: &Page) -> Vec<(f32, f32)> {
    let outside = |y| p.bars.iter().all(|b| y < b.y || y > b.y + b.height);
    let line = |i: &Item| match i.shape {
        Shape::Line { dx, dy: 0., .. } if outside(i.y) => Some((i.x, dx)),
        _ => None,
    };
    p.items.iter().filter_map(line).collect()
}

#[test]
fn later_systems_show_their_bar_number() {
    let c = note("C5", 4, "");
    let numbered = |i, extra| format!(r#"<measure number="{i}"{extra}>{c}</measure>"#);
    let measures = [
        numbered(7, ""),
        numbered(8, ""),
        numbered(9, r#" implicit="yes""#),
    ];
    let svg = part(&measures.concat()).excerpt(58., 1).svg();
    assert!(svg.contains(">8</text>"));
    assert!(!svg.contains(">7</text>") && !svg.contains(">9</text>"));
}

#[test]
fn a_held_syllable_has_a_line_to_its_last_note() {
    let sung = |text, extend| {
        let lyric = format!("<lyric><text>{text}</text>{extend}</lyric>");
        note("C5", 1, &lyric)
    };
    let c = note("C5", 1, "");
    let held = sung("ah", "<extend/>");
    let rest = "<note><rest/><duration>1</duration><type>quarter</type></note>";
    for (after, held_notes) in [
        (format!("{c}{c}{}", sung("oh", "")), 2),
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
    let start = |line| direction(&format!("<words>cresc.</words>|{line}"));
    let dashes = r#"<dashes type="start"/>"#;
    let solid = r#"<bracket type="start" line-end="none" line-type="solid"/>"#;
    for (line, stop, many) in [
        (dashes, r#"<dashes type="stop"/>"#, true),
        (solid, r#"<bracket type="stop" line-end="down"/>"#, false),
    ] {
        let p = bars(&[
            &format!("{}{c}", start(line)),
            &c,
            &format!("{}{c}", direction(stop)),
        ]);
        assert_eq!(p.svg().matches("cresc.").count(), 1);
        assert_eq!(lines(&p).len() > 5, many);
        let hook = |i: &&Item| matches!(i.shape, Shape::Line { dx: 0., .. } if i.y < p.bars[2].y && i.y > p.bars[1].y + 4.);
        assert_eq!(p.items.iter().filter(hook).count(), usize::from(!many));
    }
}

#[test]
fn brackets_join_groups_of_parts() {
    let score = |barline| {
        let names = ["A", "B", "C"].map(|id| format!(r#"<score-part id="{id}"/>"#));
        let parts = ["A", "B", "C"].map(|id| {
            format!(
                r#"<part id="{id}"><measure>{}</measure></part>"#,
                note("C5", 4, "")
            )
        });
        let xml = format!(
            r#"<score-partwise><part-list><part-group type="start"><group-symbol>bracket</group-symbol>
            <group-barline>{barline}</group-barline></part-group>{}{}<part-group type="stop"/>{}</part-list>{}</score-partwise>"#,
            names[0],
            names[1],
            names[2],
            parts.concat()
        );
        stand_engraver::Score::parse(&xml).unwrap().excerpt(58., 1)
    };
    let (apart, joined) = (score("no"), score("yes"));
    assert_eq!(glyphs(&apart, 0xe003).count(), 1);
    assert_eq!(glyphs(&apart, 0xe004).count(), 1);
    assert!(joined.items.len() > apart.items.len());
}

#[test]
fn cue_notes_are_small() {
    let cue = note("C5", 1, "").replace("<note>", "<note><cue/>");
    let sized = note("C5", 1, "").replace("<type>", r#"<type size="cue">"#);
    let p = bars(&[&format!("{}{cue}{sized}", note("C5", 1, ""))]);
    let scales = glyphs(&p, 0xe0a4).map(|i| match i.shape {
        Shape::Glyph { scale, .. } => scale,
        _ => 0.,
    });
    let scales: Vec<_> = scales.collect();
    assert!(scales[1] < scales[0] && scales[1] == scales[2]);
}

#[test]
fn a_slide_draws_a_line_between_notes() {
    let slide = |ty| format!(r#"<notations><slide type="{ty}"/></notations>"#);
    let p = bars(&[&format!(
        "{}{}",
        note("C5", 2, &slide("start")),
        note("G5", 2, &slide("stop"))
    )]);
    let line = |i: &&Item| matches!(i.shape, Shape::Line { dx, dy, .. } if dx * dy < 0.);
    assert_eq!(p.items.iter().filter(line).count(), 1);
}

#[test]
fn the_first_page_ends_with_the_copyright() {
    let xml = format!(
        r#"<score-partwise><identification><creator type="lyricist">A Poet</creator><rights>© 2026</rights></identification>
        <part><measure>{}</measure></part></score-partwise>"#,
        note("C5", 4, "")
    );
    let pages = stand_engraver::Score::parse(&xml).unwrap().layout(60., 80.);
    let p = &pages[0];
    assert!(find(p, "Words: A Poet").y < p.bars[0].y);
    assert!(find(p, "© 2026").y > p.bars[0].y + p.bars[0].height);
}

fn texts<'a>(p: &'a Page) -> Vec<(&'a str, &'static str, &'a Item)> {
    let text = |i: &'a Item| match &i.shape {
        Shape::Text { text, role, .. } => Some((text.as_str(), *role, i)),
        _ => None,
    };
    p.items.iter().filter_map(text).collect()
}

fn find<'a>(p: &'a Page, target: &str) -> &'a Item {
    texts(p).iter().find(|t| t.0 == target).unwrap().2
}

fn score(head: &str, body: &str) -> stand_engraver::Score {
    let xml =
        format!("<score-partwise>{head}<part><measure>{body}</measure></part></score-partwise>");
    stand_engraver::Score::parse(&xml).unwrap()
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
    let c = note("C5", 4, "");
    let plain = score(work, &c);
    assert_eq!((&*plain.title, &*plain.subtitle), ("Title", "Adagio"));
    let kind = "<credit-type>title</credit-type>";
    let typed = score(&format!("{work}{}", credit(kind, "", 9, "Sonata")), &c);
    assert_eq!((&*typed.title, &*typed.subtitle), ("Sonata", "Adagio"));
    // Without labels, the largest centered line is the title.
    let lines = [
        credit("", "center", 12, "Op. 1"),
        credit("", "center", 24, "Sonata"),
        credit("", "right", 12, "A Composer"),
    ];
    let placed = score(&lines.concat(), &c);
    assert_eq!((&*placed.title, &*placed.subtitle), ("Sonata", "Op. 1"));
    assert_eq!(placed.composer, "A Composer");
}

#[test]
fn words_keep_their_style_and_rehearsal_marks_their_box() {
    let words = r#"<words font-weight="bold">Allegro</words>
        <words font-style="italic">ma non troppo</words><words>(fast)</words>"#;
    let c = note("C5", 4, "");
    let p = bars(&[&format!("{}{c}", direction(words))]);
    let styles = [
        ("Allegro", "bold"),
        ("ma non troppo", "italic"),
        ("(fast)", ""),
    ];
    let found: Vec<_> = texts(&p).iter().map(|t| (t.0, t.1)).collect();
    assert!(styles.iter().all(|s| found.contains(s)));
    let mark = |extra| {
        let mark = format!("<rehearsal{extra}>A</rehearsal>");
        bars(&[&format!("{}{c}", direction(&mark))])
    };
    let (boxed, open) = (mark(""), mark(r#" enclosure="none""#));
    assert!(boxed.items.len() > open.items.len());
}

#[test]
fn pedals_print_the_signs_or_the_line_in_the_file() {
    let pedal = |ty: &str, extra: &str| direction(&format!(r#"<pedal type="{ty}"{extra}/>"#));
    let c = note("C5", 2, "");
    let page = |extra| {
        bars(&[&format!(
            "{}{c}{}{c}",
            pedal("start", extra),
            pedal("stop", extra)
        )])
    };
    let signs = |p: &Page| (glyphs(p, 0xe650).count(), glyphs(p, 0xe655).count());
    let (sign, line) = (page(""), page(r#" line="yes""#));
    assert_eq!((signs(&sign), lines(&sign).len()), ((1, 1), 0));
    assert_eq!((signs(&line), lines(&line).len()), ((0, 0), 1));
}

#[test]
fn hyphens_stand_between_syllables() {
    let sung = |syllabic, text| {
        let lyric = format!("<lyric><syllabic>{syllabic}</syllabic><text>{text}</text></lyric>");
        note("C5", 2, &lyric)
    };
    let p = bars(&[&format!("{}{}", sung("begin", "la"), sung("end", "mb"))]);
    let hyphens = lines(&p);
    let (la, mb) = (find(&p, "la").bounds(), find(&p, "mb").bounds());
    let ((first, _), (last, dx)) = (hyphens[0], hyphens[hyphens.len() - 1]);
    let (before, after) = (first - la[2], mb[0] - last - dx);
    assert!((before - after).abs() < 0.01);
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
fn a_beam_can_cross_a_barline() {
    let eighth =
        |beam: &str| note("C5", 1, &format!("<beam>{beam}</beam>")).replace("quarter", "eighth");
    let measures = [eighth("begin"), eighth("end")].map(|n| {
        format!("<measure><attributes><divisions>2</divisions></attributes>{n}</measure>")
    });
    let p = part(&measures.concat()).excerpt(58., 2);
    assert_eq!(glyphs(&p, 0xe240).chain(glyphs(&p, 0xe241)).count(), 0);
}

#[test]
fn the_files_own_breaks_are_optional() {
    let print = [
        r#"<print/>"#,
        r#"<print new-system="yes"/>"#,
        r#"<print new-page="yes"/>"#,
    ];
    let measure = |p| format!("<measure>{p}{}</measure>", note("C5", 4, ""));
    let score = part(&print.map(measure).concat());
    let breaks = LayoutOptions {
        breaks: true,
        ..Default::default()
    };
    let systems = |pages: Vec<Page>| pages.iter().map(|p| p.systems.len()).collect::<Vec<_>>();
    assert_eq!(systems(score.layout(100., 140.)), [1]);
    assert_eq!(systems(score.layout_with(100., 140., &breaks)), [2, 1]);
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
    let c = note("C5", 4, "");
    let change = |key: i8, sign: &str| {
        format!(
            "<attributes><key><fifths>{key}</fifths></key><clef><sign>{sign}</sign></clef></attributes>{c}"
        )
    };
    let measures = [change(-3, "G"), change(0, "F")].map(|m| format!("<measure>{m}</measure>"));
    let p = part(&measures.concat()).excerpt(100., 2);
    assert!(p.bars.iter().all(|b| b.system == 0));
    // The new clef precedes the barline, and naturals cancel the old key after it.
    let [_, right] = &p.bars[..] else { panic!() };
    let clef = glyphs(&p, 0xe062).next().unwrap();
    assert!(clef.bounds()[2] < right.x);
    assert_eq!(glyphs(&p, 0xe261).count(), 3);
}

#[test]
fn slurs_clear_the_notes_between_their_ends() {
    let slur =
        |ty| format!(r#"<notations><slur type="{ty}" placement="above" number="1"/></notations>"#);
    let [low, high] = ["C5", "G5"].map(|p| note(p, 1, "<stem>down</stem>"));
    let low = |ty| low.replace("</note>", &format!("{}</note>", slur(ty)));
    let p = bars(&[&format!("{}{high}{high}{}", low("start"), low("stop"))]);
    let [slur] = arcs(&p)[..] else { panic!() };
    let Shape::Arc { rise, .. } = slur.shape else {
        panic!()
    };
    let top = glyphs(&p, 0xe0a4)
        .map(|h| h.bounds()[1])
        .fold(f32::MAX, f32::min);
    assert!(slur.y + rise * 0.6 < top);
}

#[test]
fn a_whole_rest_before_other_notes_is_not_centered() {
    let rest = "<note><rest/><duration>4</duration><type>whole</type></note>";
    let c = note("C5", 4, "");
    let p = bars(&[&format!("{rest}{c}")]);
    let rest = glyphs(&p, 0xe4e3).next().unwrap().bounds();
    let head = glyphs(&p, 0xe0a2).next().unwrap().bounds();
    assert!(rest[2] < head[0]);
}

#[test]
fn a_pedal_sign_and_line_that_start_together_are_one_mark() {
    let pedal = |ty, line| direction(&format!(r#"<pedal type="{ty}" line="{line}"/>"#));
    let c = note("C5", 4, "");
    let (sign, line, stop) = (
        pedal("start", "no"),
        pedal("start", "yes"),
        pedal("stop", "yes"),
    );
    let p = bars(&[&format!("{sign}{line}{c}{stop}")]);
    let sign = glyphs(&p, 0xe650).next().unwrap().bounds();
    let touches = |i: &Item| {
        let b = i.bounds();
        matches!(i.shape, Shape::Line { .. })
            && b[0] < sign[2]
            && b[2] > sign[0]
            && b[1] < sign[3]
            && b[3] > sign[1]
    };
    assert!(!p.items.iter().any(touches));
}

#[test]
fn verses_keep_their_lines() {
    let verse = |n| format!(r#"<lyric number="{n}"><text>Ay</text></lyric>"#);
    let both = note("C5", 2, &format!("{}{}", verse(1), verse(2)));
    let p = bars(&[&format!("{both}{}", note("C5", 2, &verse(2)))]);
    let y: Vec<_> = texts(&p).iter().map(|t| t.2.y).collect();
    assert!(y[0] < y[1]);
    assert_eq!(y[1], y[2]);
}

#[test]
fn an_ending_number_stays_above_the_notes() {
    let c = note("C6", 4, "");
    let ending = r#"<barline location="left"><ending number="1" type="start"/></barline>"#;
    let p = bars(&[&format!("{ending}{c}")]);
    let (number, head) = (find(&p, "1"), glyphs(&p, 0xe0a2).next().unwrap());
    assert!(number.y < head.bounds()[1].min(p.bars[0].y));
}
