mod common;
use common::*;
use roxmltree::Document;
use stand_engraver::{LayoutOptions, NotationMode::*, Score, Shape, Wind};

fn named(extra: &str) -> String {
    note("D5", 1, extra).replacen("<note>", r#"<note id="n">"#, 1)
}

fn bar(before: &str) -> Score {
    part(&format!(
        r#"<measure id="m">{before}{}</measure>"#,
        named("")
    ))
}

fn key(fifths: i8) -> String {
    format!("<attributes><key><fifths>{fifths}</fifths></key></attributes>")
}

#[test]
fn views_reuse_the_score_and_anchors() {
    let music = bar(&key(2));
    for mode in [ShapeFour, ShapeSeven, Chant, Mensural, Jianpu] {
        let page = music.excerpt_with(50., 1, &view(mode));
        assert_eq!(page.bars[0].ids, ["m"]);
        assert!(page.svg().contains(r#"data-note="n""#));
    }
}

#[test]
fn harmony_charts_use_the_key_and_slash_bass() {
    let music = bar(&format!(
        "{}<harmony><root><root-step>E</root-step></root><kind>minor</kind>
        <bass><bass-step>G</bass-step></bass></harmony>",
        key(1)
    ));
    for (mode, label) in [(ChordChart, "Em/G"), (Nashville, "6m/1")] {
        let page = &music.layout_with(80., 100., &view(mode))[0];
        find(page, label);
        assert!(!page.svg().contains("data-note"));
    }
}

#[test]
fn figured_bass_stacks_without_overlap() {
    let page = bar("<figured-bass>
        <figure><prefix>sharp</prefix><figure-number>6</figure-number></figure>
        <figure><figure-number>4</figure-number></figure></figured-bass>")
    .excerpt(60., 1);
    let [(_, "figures", a), (_, "figures", b)] = texts(&page)[..] else {
        panic!("two figures")
    };
    assert_eq!(a.x, b.x);
    assert!(a.bounds()[3] < b.bounds()[1]);
}

#[test]
fn wind_fingerings_match_written_pitch() {
    for (wind, expected) in [
        (Wind::WhistleD, "●●●●●●"),
        (Wind::RecorderC, "●●●●●●●○"),
        (Wind::HarmonicaC, "-4"),
    ] {
        let options = LayoutOptions {
            wind: Some(wind),
            ..Default::default()
        };
        find(&bar("").excerpt_with(100., 1, &options), expected);
    }
}

#[test]
fn reduced_percussion_staves_have_no_extra_ledger_lines() {
    for count in 1..=3 {
        let page = bars(&[&format!(
            "<attributes><clef><sign>percussion</sign></clef>
            <staff-details><staff-lines>{count}</staff-lines></staff-details></attributes>
            <note><unpitched/><duration>1</duration></note>"
        )]);
        assert_eq!(
            strokes(&page).filter(|s| s.1 > 0. && s.2 == 0.).count(),
            count
        );
        assert!(page.bars[0].height > 0.);
    }
}

#[test]
fn charts_keep_decimal_alterations_and_merge_repeated_symbols_across_parts() {
    let chord = "<harmony><root><root-step>F</root-step><root-alter>1.0</root-alter></root>
        <kind>major</kind><bass><bass-step>B</bass-step><bass-alter>-1.0</bass-alter></bass></harmony>";
    let (words, n) = (direction("<words>Solo</words>"), named(""));
    let [a, b] = [&*words, ""].map(|words| measures(&[&format!("{chord}{words}{n}")]));
    let music = part(&format!("{a}</part><part>{b}"));
    for (mode, label) in [(ChordChart, "F♯/B♭"), (Nashville, "♯4/♭7")] {
        let svg = music.excerpt_with(50., 1, &view(mode)).svg();
        assert_eq!(svg.matches(label).count(), 1);
        assert!(svg.contains("Solo"));
    }
}

#[test]
fn large_print_styles_stay_inside_the_score() {
    let options = LayoutOptions {
        large_print: true,
        names: true,
        colors: true,
        ..Default::default()
    };
    let music = bar("");
    let page = music.excerpt_with(90., 1, &options);
    find(&page, "D");
    let svg = page.svg();
    let doc = Document::parse(&svg).unwrap();
    let root = doc.root_element();
    let width: f32 = root.attribute("width").unwrap().parse().unwrap();
    assert!((width - 720.).abs() < 0.01);
    assert_eq!(root.attribute("font-weight"), Some("bold"));
    let mut nodes = doc.descendants();
    assert!(nodes.any(|n| n.attribute("data-note") == Some("n") && n.has_attribute("fill")));
    assert!(!svg.contains("<style"));
    assert!(!music.excerpt(90., 1).svg().contains("bold"));
}

#[test]
fn excerpt_starts_a_line_at_a_key_change_only_when_numbers_change() {
    let n = named("");
    let music = part(&measures(&[&n, &n, &format!("{}{n}", key(2))]));
    for (mode, systems) in [(Standard, [0, 0, 0]), (Jianpu, [0, 0, 1])] {
        let page = music.excerpt_with(80., usize::MAX, &view(mode));
        assert!(page.bars.iter().map(|b| b.system).eq(systems));
    }
}

#[test]
fn jianpu_selects_one_named_voice_per_staff() {
    let upper = note("D5", 4, "<voice>lead</voice>");
    let lower = note("E5", 4, "<voice>bass</voice>");
    let music = part(&measures(&[&format!("{upper}{BACK}{lower}")]));
    for (jianpu_voice, digit) in [(0, "2"), (1, "3")] {
        let options = LayoutOptions {
            jianpu_voice,
            ..view(Jianpu)
        };
        let page = music.excerpt_with(50., 1, &options);
        let digits = page.items.iter().filter_map(|i| match &i.shape {
            Shape::Digit { text, .. } => Some(text.as_str()),
            _ => None,
        });
        assert!(digits.eq([digit]));
    }
}

#[test]
fn large_print_wraps_part_names_before_the_staff() {
    let name = "Violin in E♭, J.S.Bach Violin Concert II E major BWV1042 1. Allegro.";
    let body = measures(&[&named("")]);
    let xml = format!(
        r#"<score-partwise><part-list><score-part id="P"><part-name>{}</part-name></score-part></part-list>
        <part id="P">{body}</part><part id="Q">{body}</part></score-partwise>"#,
        name.replace('♭', "accidentalFlat")
    );
    let options = LayoutOptions {
        large_print: true,
        ..Default::default()
    };
    let p = Score::parse(&xml).unwrap().excerpt_with(72., 1, &options);
    let labels = texts(&p).into_iter().filter(|t| t.1 == "label");
    let (lines, boxes): (Vec<_>, Vec<_>) = labels.map(|t| (t.0, t.2.bounds())).unzip();
    assert!(lines.len() > 1);
    assert_eq!(lines.join(" "), name);
    assert!(boxes.iter().all(|b| b[0] > 0. && b[2] < p.bars[0].x));
}

#[test]
fn the_last_chord_clears_the_final_barline() {
    let chord =
        "<harmony><root><root-step>C</root-step></root><kind>major-seventh</kind></harmony>";
    let end = r#"<barline location="right"><bar-style>light-heavy</bar-style></barline>"#;
    let bar = [chord, &note("C4", 1, "")].concat().repeat(4) + end;
    let p = &part(&measures(&[&bar])).layout_with(24., 40., &view(ChordChart))[0];
    for [left, _, right, _] in texts(p).iter().map(|t| t.2.bounds()) {
        assert!(!strokes(p).any(|s| s.1 == 0. && s.0.x > left && s.0.bounds()[0] < right));
    }
}
