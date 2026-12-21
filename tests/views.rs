use stand_engraver::{LayoutOptions, NotationMode::*, Score, Shape, Wind};

fn score(body: &str) -> Score {
    Score::parse(&format!(
        r#"<score-partwise><part id="P"><measure id="m">{body}</measure></part></score-partwise>"#
    ))
    .unwrap()
}

const NOTE: &str = r#"<note id="n">
    <pitch><step>D</step><octave>5</octave></pitch>
    <duration>1</duration><type>quarter</type>
</note>"#;

#[test]
fn views_reuse_the_score_and_anchors() {
    let music = score(&format!(
        "<attributes><key><fifths>2</fifths></key></attributes>{NOTE}"
    ));
    for mode in [ShapeFour, ShapeSeven, Chant, Mensural, Jianpu] {
        let options = LayoutOptions {
            mode,
            ..Default::default()
        };
        let page = music.excerpt_with(50., 1, &options);
        assert_eq!(page.bars[0].ids, ["m"]);
        let svg = page.svg();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        assert!(
            doc.descendants()
                .any(|n| n.attribute("data-note") == Some("n"))
        );
    }
}

#[test]
fn harmony_charts_use_the_key_and_slash_bass() {
    let music = score(&format!(
        "<attributes><key><fifths>1</fifths></key></attributes>
        <harmony>
            <root><root-step>E</root-step></root><kind>minor</kind>
            <bass><bass-step>G</bass-step></bass>
        </harmony>{NOTE}"
    ));
    for (mode, label) in [(ChordChart, "Em/G"), (Nashville, "6m/1")] {
        let options = LayoutOptions {
            mode,
            ..Default::default()
        };
        let pages = music.layout_with(80., 100., &options);
        let svg = pages[0].svg();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        assert!(doc.descendants().any(|n| n.text() == Some(label)));
        assert!(!doc.descendants().any(|n| n.has_attribute("data-note")));
    }
}

#[test]
fn figured_bass_stacks_without_overlap() {
    let music = score(&format!(
        "<figured-bass>
            <figure><prefix>sharp</prefix><figure-number>6</figure-number></figure>
            <figure><figure-number>4</figure-number></figure>
        </figured-bass>{NOTE}"
    ));
    let page = music.excerpt(60., 1);
    let figures: Vec<_> = page
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.shape,
                Shape::Text {
                    role: "figures",
                    ..
                }
            )
        })
        .collect();
    assert_eq!(figures.len(), 2);
    assert_eq!(figures[0].x, figures[1].x);
    assert!(figures[0].bounds()[3] < figures[1].bounds()[1]);
}

#[test]
fn wind_fingerings_match_written_pitch() {
    for (instrument, expected) in [
        (Wind::WhistleD, "●●●●●●"),
        (Wind::RecorderC, "●●●●●●●○"),
        (Wind::HarmonicaC, "-4"),
    ] {
        let options = LayoutOptions {
            wind: Some(instrument),
            ..Default::default()
        };
        let page = score(NOTE).excerpt_with(100., 1, &options);
        assert!(
            page.items
                .iter()
                .any(|item| matches!(&item.shape, Shape::Text { text, .. } if text == expected))
        );
    }
}

#[test]
fn reduced_percussion_staves_have_no_extra_ledger_lines() {
    for count in 1..=3 {
        let music = score(&format!(
            "<attributes>
            <clef><sign>percussion</sign></clef>
            <staff-details><staff-lines>{count}</staff-lines></staff-details>
        </attributes><note><unpitched/><duration>1</duration></note>"
        ));
        let page = music.excerpt(50., 1);
        assert_eq!(
            page.items
                .iter()
                .filter(|i| matches!(i.shape, Shape::Line { dx, dy: 0., .. } if dx > 0.))
                .count(),
            count
        );
        assert!(page.bars[0].height > 0.);
    }
}

#[test]
fn charts_keep_decimal_alterations_and_merge_repeated_symbols_across_parts() {
    let chord = "<harmony><root><root-step>F</root-step><root-alter>1.0</root-alter></root>
        <kind>major</kind><bass><bass-step>B</bass-step><bass-alter>-1.0</bass-alter></bass></harmony>";
    let music = Score::parse(&format!(
        "<score-partwise>
            <part><measure>{chord}<direction><direction-type><words>Solo</words></direction-type></direction>{NOTE}</measure></part>
            <part><measure>{chord}{NOTE}</measure></part>
        </score-partwise>"
    )).unwrap();
    for (mode, label) in [(ChordChart, "F♯/B♭"), (Nashville, "♯4/♭7")] {
        let options = LayoutOptions {
            mode,
            ..Default::default()
        };
        let svg = music.excerpt_with(50., 1, &options).svg();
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
    let music = score(NOTE);
    let svg = music.excerpt_with(90., 1, &options).svg();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let root = doc.root_element();
    assert_eq!(root.attribute("width"), Some("720"));
    assert_eq!(root.attribute("font-weight"), Some("bold"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("style")));
    assert!(
        doc.descendants()
            .any(|n| n.attribute("data-note") == Some("n") && n.has_attribute("fill"))
    );
    assert!(doc.descendants().any(|n| n.text() == Some("D")));
    assert!(!music.excerpt(90., 1).svg().contains("bold"));
}

#[test]
fn excerpt_starts_a_line_at_each_key_change() {
    let music = Score::parse(&format!(
        "<score-partwise><part><measure>{NOTE}</measure><measure>{NOTE}</measure>
        <measure><attributes><key><fifths>2</fifths></key></attributes>{NOTE}</measure></part></score-partwise>"
    )).unwrap();
    let page = music.excerpt(80., usize::MAX);
    assert_eq!(
        page.bars.iter().map(|b| b.system).collect::<Vec<_>>(),
        [0, 0, 1]
    );
}

#[test]
fn jianpu_selects_one_named_voice_per_staff() {
    let upper = NOTE.replace("<type>", "<voice>lead</voice><type>");
    let lower = upper.replace("lead", "bass").replace(">D<", ">E<");
    let music = score(&format!(
        "{upper}<backup><duration>1</duration></backup>{lower}"
    ));
    for (jianpu_voice, digit) in [(0, "2"), (1, "3")] {
        let options = LayoutOptions {
            mode: Jianpu,
            jianpu_voice,
            ..Default::default()
        };
        let page = music.excerpt_with(50., 1, &options);
        let mut digits = page.items.iter().filter_map(|item| match &item.shape {
            Shape::Digit { text, .. } => Some(text.as_str()),
            _ => None,
        });
        assert_eq!(digits.next(), Some(digit));
        assert_eq!(digits.next(), None);
    }
}

#[test]
fn large_print_wraps_part_names_before_the_staff() {
    let name = "Violin, J.S.Bach Violin Concert II E major BWV1042 1. Allegro.";
    let xml = format!(
        r#"<score-partwise>
        <part-list><score-part id="P"><part-name>{name}</part-name></score-part></part-list>
        <part id="P"><measure>{NOTE}</measure></part>
        <part id="Q"><measure>{NOTE}</measure></part>
    </score-partwise>"#
    );
    let options = LayoutOptions {
        large_print: true,
        ..Default::default()
    };
    let p = Score::parse(&xml).unwrap().excerpt_with(72., 1, &options);
    let mut lines = vec![];
    for i in &p.items {
        if let Shape::Text {
            role: "label",
            text,
            ..
        } = &i.shape
        {
            let [l, _, r, _] = i.bounds();
            assert!(l > 0. && r < p.bars[0].x);
            lines.push(text.as_str());
        }
    }
    assert!(lines.len() > 1);
    assert_eq!(lines.join(" "), name);
}
