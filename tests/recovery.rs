mod common;
use common::glyphs;
use stand_engraver::{Score, repair_xml};

#[test]
fn repair_is_independent_of_musicxml() {
    for (broken, expected) in [
        ("<a><b>x</a></b>", "<a><b>x</b></a>"),
        ("<a>雪 & x</stray>", "<a>雪 &amp; x</a>"),
        ("<a n=A&B/>", "<a n=\"A&amp;B\"/>"),
        ("<a n=1 n='1'/>", "<a n=\"1\"/>"),
        ("<a><b>one<b>two</b></a>", "<a><b>one</b><b>two</b></a>"),
        ("<a note='A & B > C'/>", "<a note='A &amp; B > C'/>"),
        (
            "<a xmlns:t='urn:t'><t:b>π",
            "<a xmlns:t='urn:t'><t:b>π</t:b></a>",
        ),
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
    let body = "<!-- <x> & --><?pi &?><![CDATA[& </a>]]>&amp;&#65;&#x41;";
    assert_eq!(
        repair_xml(&format!("<a>{body}")).unwrap(),
        format!("<a>{body}</a>")
    );
}

#[test]
fn rejects_ambiguous_or_excessive_repairs() {
    for xml in [
        "<a x='1' x='2'/>",
        "<a x='broken/>",
        "<a><!--",
        "<a/><b/>",
        "<a><b></",
        "<!DOCTYPE a [<!ENTITY e 'data'>]><a>&e;",
        &"<a>".repeat(257),
        &format!("<a>{}</a>", "& ".repeat(257)),
    ] {
        assert!(repair_xml(xml).is_err(), "{xml}");
    }
    assert!(Score::parse("<other><part></other>").is_err());
}

#[test]
fn infers_two_staves_only_when_the_count_is_missing() {
    let xml = r#"<score-partwise><part><measure>
        <attributes><clef number="1"><sign>G</sign></clef>
        <clef number="2"><sign>F</sign></clef></attributes>
        <note><rest/><staff>1</staff></note><note><rest/><staff>2</staff></note>
    </measure></part></score-partwise>"#;
    assert!(Score::parse_strict(xml).is_err());
    let score = Score::parse(xml).unwrap();
    assert!(!score.warnings.is_empty());
    assert_eq!(score.excerpt(64., 1).staves, 2);
    let one = xml.replace("<attributes>", "<attributes><staves>1</staves>");
    assert_eq!(Score::parse(&one).unwrap().excerpt(64., 1).staves, 1);
}

#[test]
fn an_impossible_octave_costs_one_note() {
    for octave in [-2, -1, 10, 99] {
        let xml = format!(
            "<score-partwise><part><measure><note>
            <pitch><step>C</step><octave>{octave}</octave></pitch><duration>1</duration>
        </note></measure></part></score-partwise>"
        );
        assert!(Score::parse_strict(&xml).is_err());
        let score = Score::parse(&xml).unwrap();
        assert_eq!(score.warnings.len(), 1);
        let heads = glyphs(&score.excerpt(64., 1), 0xe0a4).count();
        assert_eq!(heads, usize::from(matches!(octave, -1 | 10)));
    }
}

#[test]
fn infers_a_missing_duration_from_the_note_value() {
    let score = |duration: &str| {
        let note = |extra| {
            format!(
                "<note><pitch><step>C</step><octave>4</octave></pitch>{extra}<type>quarter</type><dot/></note>"
            )
        };
        format!(
            "<score-partwise><part><measure><attributes><divisions>2</divisions></attributes>{}{}</measure></part></score-partwise>",
            note(duration),
            note("<duration>3</duration>")
        )
    };
    let svg = |xml: &str| Score::parse(xml).unwrap().excerpt(64., 1).svg();
    let clean = svg(&score("<duration>3</duration>"));
    for damaged in ["", "<duration>bad</duration>"] {
        assert_eq!(svg(&score(damaged)), clean);
        assert_eq!(Score::parse(&score(damaged)).unwrap().warnings.len(), 1);
    }
    let strict = Score::parse_strict(&score("")).unwrap();
    assert_ne!(strict.excerpt(64., 1).svg(), clean);
}
