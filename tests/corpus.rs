//! Set STAND_CORPUS to a directory of uncompressed MusicXML scores.
use stand_engraver::{Score, Shape};
use std::{collections::BTreeSet, env, fs};

#[test]
#[ignore = "needs local MusicXML"]
fn corpus() {
    let expected: BTreeSet<_> = env::var("STAND_EXPECT_REJECTS")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut rejected = BTreeSet::new();
    let (mut scores, mut count, mut overlaps, mut clipped) = (0, 0, 0, 0);
    for entry in fs::read_dir(env::var_os("STAND_CORPUS").unwrap()).unwrap() {
        let file = entry.unwrap().path();
        if !matches!(
            file.extension().and_then(|s| s.to_str()),
            Some("xml" | "musicxml")
        ) {
            continue;
        }
        let xml = fs::read_to_string(&file).unwrap();
        let mut music = match Score::parse(&xml) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{file:?}: rejected: {e}");
                rejected.insert(file.file_stem().unwrap().to_string_lossy().into_owned());
                continue;
            }
        };
        scores += 1;
        let pages = music.layout(100., 140.);
        music.truncate(2);
        let preview = music.excerpt(50., 2);
        assert!((1..=2).contains(&preview.bars.len()), "{file:?}");
        roxmltree::Document::parse(&preview.svg())
            .unwrap_or_else(|e| panic!("{file:?}: invalid preview SVG: {e}"));
        for page in pages {
            count += 1;
            assert!(!page.bars.is_empty());
            assert!(page.systems.windows(2).all(|s| s[0].1 < s[1].0));
            assert!(page.bars.iter().all(|b| b.x >= 0.
                && b.width > 0.
                && b.x + b.width <= page.width
                && b.y + b.height <= page.height));
            let mut labels: Vec<[f32; 4]> = vec![];
            for item in &page.items {
                let [x, y, u, v] = item.bounds();
                if x < 0. || y < 0. || u > page.width || v > page.height {
                    if clipped < 5 {
                        eprintln!(
                            "{file:?}: clipped {x} {y} {u} {v} on {} {}",
                            page.width, page.height
                        );
                    }
                    clipped += 1;
                }
                if matches!(
                    item.shape,
                    Shape::Text { .. } | Shape::Fret { .. } | Shape::Digit { .. }
                ) {
                    if labels
                        .iter()
                        .any(|&[a, b, c, d]| x < c && y < d && u > a && v > b)
                    {
                        if overlaps < 5 {
                            eprintln!("{file:?}: overlap {x} {y} {u} {v}");
                        }
                        overlaps += 1;
                    }
                    labels.push([x, y, u, v]);
                }
            }
        }
    }
    println!(
        "{scores} scores and previews, {count} pages; {} rejected; {clipped} clipped items, {overlaps} overlapping text boxes",
        rejected.len()
    );
    assert!(scores > 0);
    assert_eq!(rejected, expected);
    assert_eq!((clipped, overlaps), (0, 0));
}
