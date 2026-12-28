mod common;
use common::*;
use stand_engraver::Shape;

const TAB: &str = "<attributes><clef><sign>TAB</sign></clef></attributes>";
const PAIRED: &str = "<attributes><staves>2</staves><clef number=\"1\"><sign>G</sign></clef>
    <clef number=\"2\"><sign>TAB</sign></clef></attributes>";

fn fretted(pitch: &str, string: usize, fret: u8, mark: &str, technical: &str) -> String {
    let place = format!("<string>{string}</string><fret>{fret}</fret>{technical}");
    let notations = format!("<notations>{mark}<technical>{place}</technical></notations>");
    note(pitch, 1, &notations)
}

#[test]
fn strings_break_around_frets_and_bends_keep_their_targets() {
    for strings in 4..=8 {
        // The seven-string corpus fixture incorrectly declares six lines.
        let declared = if strings == 7 { 6 } else { strings };
        let bends = "<bend><bend-alter>2</bend-alter></bend>
            <bend><bend-alter>-2</bend-alter><release/></bend>";
        let lines =
            format!("</clef><staff-details><staff-lines>{declared}</staff-lines></staff-details>");
        let p = bars(&[&format!(
            "{}{}<note><unpitched/><duration>1</duration><type>quarter</type>
            <notations><technical><string>1</string></technical></notations></note>",
            TAB.replace("</clef>", &lines),
            fretted("E3", strings, 12, "", bends)
        )]);
        let frets = frets(&p);
        assert_eq!(frets.len(), 2);
        assert!((frets[0].y - frets[1].y - p.bars[0].height).abs() < 1e-5);
        for f in frets {
            let crosses = |i: f32, dx| i < f.x && i + dx > f.x;
            assert!(!strokes(&p).any(|(i, dx, dy, _)| dy == 0. && i.y == f.y && crosses(i.x, dx)));
        }
        let svg = p.svg();
        // The bend rises to its label and falls back to the string.
        for text in ["12", "x", "full"] {
            assert_eq!(svg.matches(&format!(">{text}</text>")).count(), 1);
        }
    }
}

#[test]
fn tab_connections_survive_a_system_break() {
    for (effect, target, fret) in [
        ("tied", "D4", 2),
        ("hammer-on", "E4", 4),
        ("pull-off", "C4", 0),
        ("slide", "E4", 4),
    ] {
        let noted = |ty, pitch, fret| {
            let mark = &*format!(r#"<{effect} type="{ty}"/>"#);
            let (outer, inner) = match effect {
                "tied" | "slide" => (mark, ""),
                _ => ("", mark),
            };
            fretted(pitch, 1, fret, outer, inner)
        };
        let start = format!("{TAB}{}", noted("start", "D4", 2));
        let p = bars(&[&start, &noted("stop", target, fret)]);
        let (top, bottom) = p.systems[1];
        let joins = |shape: &Shape| match shape {
            Shape::Line { dy, .. } => effect == "slide" && *dy < 0.,
            Shape::Arc { .. } => effect != "slide",
            _ => false,
        };
        let mut items = p.items.iter();
        assert!(
            items.any(|i| (top..=bottom).contains(&i.y) && joins(&i.shape)),
            "{effect}"
        );
    }
}

#[test]
fn drum_positions_and_similes_are_written_not_expanded() {
    let p = part(&measures(&[
        r#"<attributes><clef><sign>percussion</sign></clef></attributes>
        <note id="hat"><unpitched><display-step>G</display-step><display-octave>5</display-octave>
        </unpitched><duration>1</duration><type>quarter</type><notehead>x</notehead></note>"#,
        r#"<attributes><measure-style><measure-repeat type="start">1</measure-repeat>
        </measure-style></attributes><note><rest/><duration>4</duration></note>"#,
    ]))
    .excerpt(60., 2);
    assert_eq!(p.bars.len(), 2);
    let hat = glyphs(&p, 0xe0a9).next().unwrap();
    assert!(matches!(&hat.shape, Shape::Glyph { id, .. } if id == "hat"));
    assert!(hat.y < p.bars[0].y);
    assert_eq!(glyphs(&p, 0xe500).count(), 1);
}

#[test]
fn octave_shifts_do_not_change_strings_and_frets_have_room() {
    let shift = direction(r#"<octave-shift type="down"/>"#);
    let voice = |voice, fret| {
        let place = format!("<string>2</string><fret>{fret}</fret>");
        format!(
            "<note><duration>4</duration><voice>{voice}</voice>
            <notations><technical>{place}</technical></notations></note>"
        )
    };
    let p = bars(&[&format!(
        "{TAB}{shift}{}{BACK}{}",
        voice(1, 10),
        voice(2, 13)
    )]);
    let [a, b] = frets(&p)[..] else {
        panic!("two frets")
    };
    assert_eq!(a.y, b.y);
    assert!((a.y - p.bars[0].y - p.bars[0].height / 5.).abs() < 0.001);
    let [a, b] = [a.bounds(), b.bounds()];
    assert!(a[2] < b[0] || b[2] < a[0]);
}

#[test]
fn a_staff_can_leave_tab() {
    let (g, tab) = (TAB.replace("TAB", "G"), fretted("E4", 1, 0, "", ""));
    for (end, start) in [("", &*g), (&g, "")] {
        let first = format!("{TAB}{tab}{end}");
        let second = format!("{start}{}", note("C4", 1, ""));
        let p = part(&measures(&[&first, &second])).excerpt(60., 2);
        assert_eq!(frets(&p).len(), 1);
        assert_eq!(glyphs(&p, 0xe0a4).count(), 1);
        assert_eq!(p.bars[1].height, 4.);
    }
}

#[test]
fn notation_beside_tab_keeps_its_fingerings() {
    let techniques =
        "<hammer-on type=\"start\">H</hammer-on><bend><bend-alter>2</bend-alter></bend>";
    let fingers = "<fingering>3</fingering><pluck>i</pluck>";
    let marks = format!("<notations><technical>{fingers}{techniques}</technical></notations>");
    // Some files repeat the fingerings at the TAB, shown or hidden.
    for print in ["yes", "no"] {
        let copy = format!(
            "<notations print-object=\"{print}\"><technical>{fingers}</technical></notations><staff>2</staff></note>"
        );
        let tab = fretted("E4", 1, 0, "", techniques).replace("</note>", &copy);
        let p = bars(&[&format!(
            "{PAIRED}{}<backup><duration>1</duration></backup>{tab}",
            note("E4", 1, &marks)
        )]);
        let svg = p.svg();
        // Each is drawn once, the techniques at the TAB.
        assert!(!svg.contains("↑full"));
        for text in ["3", "i", "H", "full"] {
            assert_eq!(svg.matches(&format!(">{text}</text>")).count(), 1, "{text}");
        }
        assert!(find(&p, "3").y < p.bars[0].y);
    }
}

#[test]
fn a_tab_fingering_is_left_out_only_where_its_note_has_it_on_the_notation() {
    let finger = "<fingering>4</fingering>";
    let marked = format!("<notations><technical>{finger}</technical></notations>");
    let on_tab = |n: String| n.replace("</note>", "<staff>2</staff></note>");
    // The lower note has the fingering on both staves, the upper one on the TAB or not at all.
    for (upper, drawn) in [("", 1), (finger, 2)] {
        let music = [
            note("C4", 1, &marked),
            in_chord(&note("F4", 1, "")),
            "<backup><duration>1</duration></backup>".into(),
            on_tab(fretted("C4", 2, 1, "", finger)),
            on_tab(in_chord(&fretted("F4", 1, 1, "", upper))),
        ]
        .concat();
        let p = bars(&[&format!("{PAIRED}{music}")]);
        let shown = texts(&p).iter().filter(|t| t.0 == "4").count();
        assert_eq!(shown, drawn);
    }
}

#[test]
fn hidden_notations_are_not_drawn() {
    let bend = "<technical><bend><bend-alter>2</bend-alter></bend></technical>";
    for (staff, signs) in [
        (TAB, bend),
        (TAB, "<technical><fingering>3</fingering></technical>"),
        ("", bend),
        ("", "<articulations><staccato/></articulations>"),
        ("", "<dynamics><f/></dynamics>"),
        ("", "<fermata/>"),
        (
            "",
            "<technical><harmonic><artificial/><touching-pitch/></harmonic></technical>",
        ),
    ] {
        let draw = |notations: &str| {
            let end = format!("{notations}</note>");
            let n = fretted("E4", 1, 0, "", "").replace("</note>", &end);
            bars(&[&format!("{staff}{n}")]).svg()
        };
        let hidden = format!("<notations print-object=\"no\">{signs}</notations>");
        assert_eq!(draw(&hidden), draw(""), "{signs}");
        assert_ne!(draw(&hidden.replace("no\"", "yes\"")), draw(""), "{signs}");
    }
}

#[test]
fn a_grace_note_and_its_main_note_keep_their_own_fingerings() {
    let finger = "<fingering>4</fingering>";
    let marked = format!("<notations><technical>{finger}</technical></notations>");
    let grace = |n: String| {
        n.replace("<note>", "<note><grace/>")
            .replace("<duration>1</duration>", "")
    };
    let on_tab = |n: String| n.replace("</note>", "<staff>2</staff></note>");
    // One has its fingering on the notation, the other on the TAB.
    for [a, b, c, d] in [[&*marked, "", "", finger], ["", &*marked, finger, ""]] {
        let music = [
            grace(note("E4", 1, a)),
            note("E4", 1, b),
            "<backup><duration>1</duration></backup>".into(),
            on_tab(grace(fretted("E4", 1, 0, "", c))),
            on_tab(fretted("E4", 1, 0, "", d)),
        ]
        .concat();
        let p = bars(&[&format!("{PAIRED}{music}")]);
        assert_eq!(texts(&p).iter().filter(|t| t.0 == "4").count(), 2);
    }
}

#[test]
fn a_visible_tab_position_wins_over_a_hidden_one() {
    let place = |string, fret, print| {
        fretted("E4", string, fret, "", "")
            .split_once("<notations>")
            .map(|(_, rest)| format!("<notations print-object=\"{print}\">{rest}"))
            .unwrap()
            .replace("</note>", "")
    };
    let draw = |places: &str| bars(&[&format!("{TAB}{}", note("E4", 1, places))]).svg();
    let (hidden, visible) = (place(1, 0, "no"), place(2, 5, "yes"));
    assert_eq!(draw(&format!("{hidden}{visible}")), draw(&visible));
    // A hidden position still places a note that has no other.
    assert!(draw(&hidden).contains(">0</text>"));
}
