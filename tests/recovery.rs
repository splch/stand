mod common;
use common::glyphs;
use stand_engraver::{Score, repair_xml};

fn wrap(measure: &str) -> String {
    format!("<score-partwise><part><measure>{measure}</measure></part></score-partwise>")
}

#[test]
fn repair_is_independent_of_musicxml() {
    for (broken, expected) in [
        ("<a><b>x</a></b>", "<a><b>x</b></a>"),
        ("<a>雪 & x</stray>", "<a>雪 &amp; x</a>"),
        ("<a n=A&B/>", "<a n=\"A&amp;B\"/>"),
        ("<a n=1 n='1'/>", "<a n=\"1\"/>"),
        ("<a><b>one<b>two</b></a>", "<a><b>one</b><b>two</b></a>"),
        ("<a note='A & B > C'/>", "<a note='A &amp; B > C'/>"),
        ("<a xmlns:t='u'><t:b>π", "<a xmlns:t='u'><t:b>π</t:b></a>"),
        ("<a><b>x</b><c d='e", "<a><b>x</b></a>"),
    ] {
        assert_eq!(repair_xml(broken).unwrap(), expected);
    }
}

#[test]
fn intact_siblings_reveal_the_missing_end_tag() {
    let clean = "<r><a><b>x</b><c/></a><a><b>y</b><c/></a></r>";
    let broken = clean.replacen("</b>", "", 1);
    assert_eq!(repair_xml(&broken).unwrap(), clean);
}

#[test]
fn preserves_comments_cdata_and_entities() {
    let clean = "<a><!-- <x> & --><?pi &?><![CDATA[& </a>]]>&amp;&#65;&#x41;</a>";
    let broken = clean.strip_suffix("</a>").unwrap();
    assert_eq!(repair_xml(broken).unwrap(), clean);
}

#[test]
fn rejects_ambiguous_or_excessive_repairs() {
    for xml in [
        "<a x='1' x='2'/>",
        "<a x='broken/>",
        "<a><!--",
        "<a/><b/>",
        "<!DOCTYPE a [<!ENTITY e 'data'>]><a>&e;",
        &"<a>".repeat(257),
        &format!("<a>{}</a>", "& ".repeat(257)),
    ] {
        assert!(repair_xml(xml).is_err(), "{xml}");
    }
    assert!(Score::parse("<other><part></other>").is_err());
}

#[test]
fn moves_a_note_from_a_missing_staff() {
    let xml = wrap("<note><staff>0</staff><rest/></note>");
    assert!(Score::parse_strict(&xml).is_err());
    let warnings = Score::parse(&xml).unwrap().warnings;
    assert!(warnings.len() == 1 && warnings[0].starts_with("part 1, measure 1: "));
}

#[test]
fn infers_two_staves_only_when_the_count_is_missing() {
    let xml = wrap(
        r#"<attributes><clef number="1"><sign>G</sign></clef>
        <clef number="2"><sign>F</sign></clef></attributes>
        <note><rest/><staff>1</staff></note><note><rest/><staff>2</staff></note>"#,
    );
    assert!(Score::parse_strict(&xml).is_err());
    let score = Score::parse(&xml).unwrap();
    assert!(!score.warnings.is_empty());
    assert_eq!(score.excerpt(64., 1).staves, 2);
    let one = xml.replace("<attributes>", "<attributes><staves>1</staves>");
    assert_eq!(Score::parse(&one).unwrap().excerpt(64., 1).staves, 1);
}

#[test]
fn an_impossible_octave_costs_one_note() {
    for (octave, heads) in [(-2, 0), (-1, 1), (10, 1), (99, 0)] {
        let pitch = format!("<pitch><step>C</step><octave>{octave}</octave></pitch>");
        let xml = wrap(&format!("<note>{pitch}<duration>1</duration></note>"));
        assert!(Score::parse_strict(&xml).is_err());
        let score = Score::parse(&xml).unwrap();
        assert_eq!(score.warnings.len(), 1);
        assert_eq!(glyphs(&score.excerpt(64., 1), 0xe0a4).count(), heads);
    }
}

#[test]
fn infers_a_missing_duration_from_the_note_value() {
    let score = |duration: &str| {
        let pitch = "<pitch><step>C</step><octave>4</octave></pitch>";
        let note = |d| format!("<note>{pitch}{d}<type>quarter</type><dot/></note>");
        let notes = note(duration) + &note("<duration>3</duration>");
        wrap(&format!(
            "<attributes><divisions>2</divisions></attributes>{notes}"
        ))
    };
    let svg = |score: Score| score.excerpt(64., 1).svg();
    let clean = svg(Score::parse(&score("<duration>3</duration>")).unwrap());
    for damaged in ["", "<duration>bad</duration>"] {
        let score = Score::parse(&score(damaged)).unwrap();
        assert_eq!(score.warnings.len(), 1);
        assert_eq!(svg(score), clean);
    }
    assert_ne!(svg(Score::parse_strict(&score("")).unwrap()), clean);
}

#[test]
fn a_part_that_ends_early_leaves_empty_bars() {
    let part = |bars| {
        let bar = "<measure><note><rest/><duration>1</duration></note></measure>";
        format!("<part>{}</part>", bar.repeat(bars))
    };
    for (first, second) in [(3, 1), (1, 3)] {
        let xml = format!(
            "<score-partwise>{}{}</score-partwise>",
            part(first),
            part(second)
        );
        assert!(Score::parse_strict(&xml).is_err());
        let score = Score::parse(&xml).unwrap();
        assert_eq!(score.warnings.len(), 1);
        assert_eq!(score.excerpt(64., 3).bars.len(), 3);
    }
}

#[test]
fn an_unsupported_alteration_moves_to_the_nearest_quarter_tone() {
    let sharps = |alter: &str| {
        let pitch = format!("<step>C</step><alter>{alter}</alter><octave>5</octave>");
        let xml = wrap(&format!(
            "<note><pitch>{pitch}</pitch><duration>1</duration></note>"
        ));
        let score = Score::parse(&xml).unwrap();
        assert_eq!(score.warnings.len(), 1);
        let page = score.excerpt(64., 1);
        assert_eq!(glyphs(&page, 0xe0a4).count(), 1);
        glyphs(&page, 0xe262).count()
    };
    assert_eq!([sharps("0.2"), sharps("0.9")], [0, 1]);
}
