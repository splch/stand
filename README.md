# Stand

Stand turns partwise MusicXML into SVG sheet music, from the command line or as a Rust library that reports where each bar lands.

![The opening of Schubert’s “Die Forelle” for voice and piano, with two verses of lyrics, rendered by Stand](reports/excerpt.svg)

*Schubert, “Die Forelle”, from the [OpenScore Lieder Corpus](https://github.com/OpenScore/Lieder) (CC0).*

## Render a score

From the repository root, with Rust 1.88 or later:

```sh
mkdir -p output
cargo run --locked -- tests/alto.musicxml output
```

Open `output/page-1.svg` in a browser. Music glyphs from [Stand Alto](alto.py) are embedded as paths. Lyrics, labels, and fret numbers use the viewer’s fonts.

To install the CLI, run `cargo install --locked stand-engraver`, then `stand-engraver [options] score.musicxml [output-directory]`. The directory must exist and defaults to the current one. Stand overwrites `page-1.svg`, `page-2.svg`, and so on.

`--excerpt` reads standard input and writes one image without the title block. It takes a width in **staff spaces**, the distance between adjacent staff lines, and the most bars to print per line.

```sh
cargo run --locked -- --excerpt 64 1 < tests/alto.musicxml > output/excerpt.svg
```

## Choose a notation

Put options before the filename or `--excerpt`, as in `--shape-seven --large-print score.musicxml`.

| View | Output |
| --- | --- |
| `--chords` | One chart of the chord symbols from all parts. |
| `--nashville` | The same chart, numbered from the tonic, even in minor keys. |
| `--shape-four`, `--shape-seven` | Noteheads shaped by scale degree. Written shapes take precedence. |
| `--jianpu`, `--jianpu-voice N` | Numbered notation for voice N on each pitched staff, counted from 1 (default) in order of appearance. In minor keys, `1` marks the relative major tonic. |
| `--chant`, `--mensural` | Previews with four-line square or mensural-style noteheads, but no historical rhythms, neumes, or ligatures. |

`--large-print` enlarges symbols, thickens lines, and sets labels in bold. `--colors` colors noteheads by letter, and `--names` prints note names below pitched staves. `--breaks` keeps the file’s line and page breaks, splitting only lines that don’t fit.

Add fingerings with one of these guides, which follow written pitch and skip unknown fingerings:

- `--harmonica-c` uses Richter tuning: `+` blow, `-` draw, `'` bend.
- `--whistle-d` and `--recorder-c` (Baroque soprano) cover the first-octave scale. Read holes from left to right, starting at the top hole or the recorder’s thumb hole. A filled circle marks a closed hole.

## Use the Rust library

Run `cargo add stand-engraver`. Parse the score once, then call `layout` whenever the space changes.

```rust
use stand_engraver::Score;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let xml = std::fs::read_to_string("tests/alto.musicxml")?;
    let mut score = Score::parse(&xml)?;

    for (i, page) in score.layout(100.0, 140.0).iter().enumerate() {
        for bar in &page.bars {
            println!("Page {}: {:?} at ({}, {})", i + 1, bar.ids, bar.x, bar.y);
        }
    }

    score.truncate(4);
    std::fs::write("preview.svg", score.excerpt(100.0, 2).svg())?;
    Ok(())
}
```

`decode` turns the bytes of a plain or compressed file into XML. `layout_with` and `excerpt_with` take `&LayoutOptions` to switch views without reparsing. `LayoutOptions::jianpu_voice` counts from zero.

### Match the page to the source

- `Page::bars` holds one `Anchor` per printed bar, spanning every part from the top staff line to the bottom one.
- `Anchor::ids` lists the source measure IDs. A measure without an `id` gets zero-based part and measure positions, such as `p0m0`. A multimeasure rest keeps every ID, and `Anchor::count` gives its length in bars.
- `Anchor::system` indexes `Page::systems`, the top and bottom of each line of music, including markings.
- `Item::bounds()` returns a shape’s `[left, top, right, bottom]`. In the SVG, `data-note` links noteheads, rests, Jianpu digits, and frets to source note IDs.

Coordinates start at the page’s top left and increase rightward and downward. Scale overlays by `page.width` and `page.height`, since a dense system can exceed the requested size. One staff space spans 180 `viewBox` units and displays at 8 pixels, or 12 in large print.

## Compared with other programs

![Six bar charts. Stand fills the fewest pages on mixed scores (240; the others 272 to 326) and songs (118; the others 121 to 180), uses the least CPU time (0.01 seconds; the others 0.18 to 5.9) and draws the most notation (164 of 168 features; MuseScore draws 145). MuseScore spaces notes most evenly (1.8% variation), ahead of Stand (2.4%). LilyPond has the largest lyrics (1.88 spaces), ahead of Stand (1.54).](reports/comparison.svg)

Measured in December 2026 with Verovio 6.5.0, MuseScore 4.7.8, LilyPond 2.26.0, OSMD 3.0.0, and alphaTab 1.9.0:

- **Pages** cover the 138 scores that all six programs could draw. The lead on songs is narrow: on 90 other songs Stand used 2% less paper than Verovio, give or take 2%.
- **CPU time** is for one score of 380 notes and includes startup, plus Python for Verovio and Node for alphaTab.
- **Notation** counts features that changed the page, not whether they were drawn well. Of the 168, 125 came from this README, and Stand has since added most of those it lacked, so this favors Stand.
- **Uneven spacing** is how much the widths of equal notes vary within a line, across 69 melodies.

## MusicXML support

Stand reads `score-partwise` files, plain or compressed (`.mxl`), in UTF-8, UTF-16 or Latin-1. Every part must have the same measures in the same order. Stand draws repeats and endings as written and numbers the first bar of each later system. The title block shows the text printed on the file’s first page, or else its metadata.

| Feature | Support and limits |
| --- | --- |
| Staves | Multiple voices, one to twelve lines, small staves, marks where a staff divides, cross-staff beams, clef changes, cue notes, ties, lyrics, dynamics, part brackets and braces, chord symbols and diagrams, percussion, scordatura, and accordion registration. A key change inside a bar appears at the next bar. |
| Rhythm | Maxima through 1024th notes and rests. Tuplets show numbers, ratios, and brackets as written. Beams can cross barlines within a line and fan out. Tempo marks support dotted beats, rates, beat-to-beat changes, and swing. |
| Pitch | Shape notes, quarter tones in notes and key signatures, sori, koron, and figured bass. Finer alterations print as the nearest quarter tone. Stand ignores octave limits in key signatures. |
| Phrasing | Slurs pair by number across voices and staves, and glissandi and slides within one staff. Slurs arch over the notes between their ends and can be dashed. Stand ignores control points and omits any curve missing an end. Arpeggios span one chord, and tremolos one or two notes. |
| TAB | Each note needs a string number, counted from 1 on the top line. A missing fret prints as `?`. Arrows show bends, and lines show whammy-bar dips. The title block names capos and any tuning but standard guitar’s. |
| Symbols in text | Stand uses Alto outlines or text such as percussion names, and finds signs by their SMuFL name. Other private-use characters depend on the viewer’s fonts. |

Spacing, text sizes and Alto’s outlines were [tuned](https://github.com/splch/stand/blob/main/reports/engraving-tuning.md) to fit as much legible music on a page as possible, and checked on 3,250 other scores. Legibility is modeled from published reading limits, not tested on readers.

Stand rejects unsupported clefs and scores over three million XML nodes.

### Recovery

By default, Stand repairs common XML errors, accepts octaves −1 and 10, infers two staves from numbered clefs and notes, takes a missing duration from the note value, adds empty bars to a part that ends early, replaces characters that aren’t valid UTF-8, moves notes on missing staves to the part’s last staff, and prints a rest for any note it can’t read. **Check stderr or `Score::warnings` for repairs**, since a misplaced end tag can change the music. To disable repairs, pass `--strict` or call `Score::parse_strict`. Neither mode validates the MusicXML schema. `repair_xml` repairs any XML.

## Development

Run the same checks as CI:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run font.py --check
```

`cargo run --locked --example proof -- tests/alto.musicxml` saves the first page as `tests/alto.png`.

The corpus test checks local `.xml` and `.musicxml` files for page bounds, text overlaps, and two-bar previews. `STAND_EXPECT_REJECTS` lists files it should reject, without extensions and separated by spaces.

```sh
STAND_CORPUS=/path/to/scores cargo test --locked --test corpus -- --ignored --nocapture
```

To change Stand Alto, edit [alto.py](alto.py) and run `uv run font.py` to regenerate the [glyph table](src/font.rs). Add `--export output/alto` to write UFO, OpenType, and SMuFL metadata files.

## License

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE)
