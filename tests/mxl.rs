use stand_engraver::{Score, decode};

const CONTAINER: &str =
    r#"<container><rootfiles><rootfile full-path="score.xml"/></rootfiles></container>"#;

// Deflate allows stored blocks, so the archive needs no compressor.
fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let (mut zip, mut directory) = (vec![], vec![]);
    for (name, text) in files {
        let [a, b] = (text.len() as u16).to_le_bytes();
        let data = [&[1, a, b, !a, !b], text.as_bytes()].concat();
        let sizes = [data.len() as u32, text.len() as u32].map(u32::to_le_bytes);
        let fields = [
            &[20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            sizes.as_flattened(),
            &[name.len() as u8, 0, 0, 0],
        ]
        .concat();
        let start = (zip.len() as u32).to_le_bytes();
        let name = name.as_bytes();
        let entry = [b"PK\x01\x02\x14\0", &*fields, &[0; 10], &start, name];
        directory.extend(entry.concat());
        zip.extend([b"PK\x03\x04", &*fields, name, &data].concat());
    }
    let count = files.len() as u8;
    let place = [directory.len() as u32, zip.len() as u32].map(u32::to_le_bytes);
    zip.extend(directory);
    zip.extend(b"PK\x05\x06\0\0\0\0");
    zip.extend([count, 0, count, 0]);
    zip.extend([place.as_flattened(), &[0, 0]].concat());
    zip
}

#[test]
fn an_archive_opens_the_score_its_container_names() {
    let files = [
        ("META-INF/container.xml", CONTAINER),
        ("other.xml", "<no/>"),
        ("score.xml", "<score/>"),
    ];
    assert_eq!(decode(archive(&files)).unwrap(), "<score/>");
    assert_eq!(decode(b"<score/>".to_vec()).unwrap(), "<score/>");
    assert!(decode(archive(&files[1..])).is_err());
    assert!(decode(archive(&files[..2])).is_err());
}

#[test]
fn a_damaged_archive_does_not_panic() {
    let files = [
        ("META-INF/container.xml", CONTAINER),
        ("score.xml", "<score/>"),
    ];
    let whole = archive(&files);
    for end in 2..whole.len() - 2 {
        assert!(decode(whole[..end].to_vec()).is_err(), "{end}");
    }
    for i in 2..whole.len() {
        let mut damaged = whole.clone();
        damaged[i] ^= 0xff;
        let _ = decode(damaged);
    }
}

#[test]
fn text_in_other_encodings_is_read() {
    let wide = |s: &str, order: fn(u16) -> [u8; 2]| {
        let units = "\u{feff}".encode_utf16().chain(s.encode_utf16());
        units.flat_map(order).collect::<Vec<u8>>()
    };
    let text = "<a>é𝄞</a>";
    assert_eq!(decode(wide(text, u16::to_le_bytes)).unwrap(), text);
    assert_eq!(decode(wide(text, u16::to_be_bytes)).unwrap(), text);
    let latin = b"<?xml version='1.0' encoding='ISO-8859-1'?><a>\xe9</a>";
    assert!(decode(latin.to_vec()).unwrap().ends_with("<a>é</a>"));
    let score = b"<score-partwise><!-- \xff --><part><measure/></part></score-partwise>";
    let xml = decode(score.to_vec()).unwrap();
    assert_eq!(Score::parse(&xml).unwrap().warnings.len(), 1);
    assert!(Score::parse_strict(&xml).is_err());
}
