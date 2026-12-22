use stand_engraver::decode;

const CONTAINER: &str =
    r#"<container><rootfiles><rootfile full-path="score.xml"/></rootfiles></container>"#;

// Deflate allows stored blocks, so the archive needs no compressor.
fn archive(files: &[(&str, &str)]) -> Vec<u8> {
    let (mut zip, mut directory) = (vec![], vec![]);
    for (name, text) in files {
        let length = text.len() as u16;
        let mut data = vec![1];
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend(text.as_bytes());
        let mut fields = vec![20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        fields.extend((data.len() as u32).to_le_bytes());
        fields.extend((text.len() as u32).to_le_bytes());
        fields.extend((name.len() as u16).to_le_bytes());
        fields.extend([0, 0]);
        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(&fields);
        directory.extend([0; 10]);
        directory.extend((zip.len() as u32).to_le_bytes());
        directory.extend(name.as_bytes());
        zip.extend(b"PK\x03\x04");
        zip.extend(&fields);
        zip.extend(name.as_bytes());
        zip.extend(data);
    }
    let start = zip.len() as u32;
    zip.extend(&directory);
    zip.extend(b"PK\x05\x06\0\0\0\0");
    zip.extend([files.len() as u8, 0, files.len() as u8, 0]);
    zip.extend((directory.len() as u32).to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend([0, 0]);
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
}

#[test]
fn a_damaged_archive_is_an_error() {
    let whole = archive(&[
        ("META-INF/container.xml", CONTAINER),
        ("score.xml", "<score/>"),
    ]);
    for end in 2..whole.len() - 2 {
        assert!(decode(whole[..end].to_vec()).is_err(), "{end}");
    }
    for i in 2..whole.len() {
        let mut damaged = whole.clone();
        damaged[i] ^= 0xff;
        let _ = decode(damaged);
    }
    assert!(decode(archive(&[("score.xml", "<score/>")])).is_err());
}
