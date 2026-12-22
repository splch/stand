//! Set STAND_CORPUS to a directory of uncompressed MusicXML scores.
use stand_engraver::{Score, Shape};
use std::{collections::BTreeSet, env, fs};

#[test]
#[ignore = "needs local MusicXML"]
fn corpus() {
    let expected = env::var("STAND_EXPECT_REJECTS").unwrap_or_default();
    let expected: BTreeSet<_> = expected.split_whitespace().map(str::to_owned).collect();
    let mut rejected = BTreeSet::new();
    let (mut scores, mut count, mut overlaps, mut clipped) = (0, 0, 0, 0);
    for entry in fs::read_dir(env::var_os("STAND_CORPUS").unwrap()).unwrap() {
        let file = entry.unwrap().path();
        let extension = file.extension().unwrap_or_default();
        if extension != "xml" && extension != "musicxml" {
            continue;
        }
        let mut music = match Score::parse(&fs::read_to_string(&file).unwrap()) {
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
        if let Err(e) = roxmltree::Document::parse(&preview.svg()) {
            panic!("{file:?}: invalid preview SVG: {e}");
        }
        for page in pages {
            count += 1;
            let (w, h) = (page.width, page.height);
            assert!(!page.bars.is_empty());
            assert!(page.systems.windows(2).all(|s| s[0].1 < s[1].0));
            let fits = |x, y, u, v| x >= 0. && y >= 0. && u <= w && v <= h;
            for b in &page.bars {
                assert!(b.width > 0. && fits(b.x, b.y, b.x + b.width, b.y + b.height));
            }
            let mut labels: Vec<[f32; 4]> = vec![];
            for item in &page.items {
                let [x, y, u, v] = item.bounds();
                if !fits(x, y, u, v) {
                    clipped += 1;
                    eprintln!("{file:?}: clipped {x} {y} {u} {v} on {w} {h}");
                }
                if let Shape::Text { .. } | Shape::Fret { .. } | Shape::Digit { .. } = item.shape {
                    let covers = |&[a, b, c, d]: &[f32; 4]| x < c && y < d && u > a && v > b;
                    if labels.iter().any(covers) {
                        overlaps += 1;
                        eprintln!("{file:?}: overlap {x} {y} {u} {v}");
                    }
                    labels.push([x, y, u, v]);
                }
            }
        }
    }
    println!(
        "{scores} scores and previews, {count} pages, {} rejected",
        rejected.len()
    );
    assert!(scores > 0);
    assert_eq!(rejected, expected);
    assert_eq!((clipped, overlaps), (0, 0));
}
