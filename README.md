# Stand

Stand turns partwise MusicXML into SVG sheet music. Render a score from the command line, or use the Rust library to highlight bars as the score reflows.

![Sheet music rendered by Stand](https://github.com/user-attachments/assets/39aa24f8-d7cd-4c5f-9dc8-258ff435bbdc)

## Render a score

From the repository root, with Rust 1.88 or later:

```sh
mkdir -p output
cargo run --locked -- tests/alto.musicxml output
```

Open `output/page-1.svg` in a browser. Stand embeds music glyphs from its [Stand Alto](alto.py) typeface as SVG paths. Lyrics, labels, and fret numbers use the viewer’s fonts.

To install the CLI, run `cargo install --locked stand-engraver`. Then run `stand-engraver [options] score.musicxml [output-directory]`. The directory must exist and defaults to the current one. Stand overwrites `page-1.svg`, `page-2.svg`, and so on.

`--excerpt` reads standard input and writes one continuous image without the title block.

```sh
cargo run --locked -- --excerpt 64 1 < tests/alto.musicxml > output/excerpt.svg
```

It takes a width in **staff spaces**, the distance between adjacent staff lines, and the most bars to print per line. To keep only the opening bars, call `Score::truncate` in Rust.

## Choose a notation

Put options before the filename or `--excerpt`.

```sh
cargo run --locked -- --shape-seven --large-print tests/alto.musicxml output
```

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

Run `cargo add stand-engraver`. Parse the score once, then call `layout` whenever the available space changes.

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

For files that may be compressed, `decode` turns the bytes into XML.

`layout_with` and `excerpt_with` take `&LayoutOptions` to switch views without reparsing. `LayoutOptions::jianpu_voice` counts from zero.

### Match the page to the source

- `Page::bars` holds one `Anchor` per printed bar, spanning every part from the top staff line to the bottom one.
- `Anchor::ids` lists the source measure IDs. A measure without an `id` gets zero-based part and measure positions, such as `p0m0`. A multimeasure rest keeps every ID, and `Anchor::count` gives its length in bars.
- `Anchor::system` indexes `Page::systems`, the top and bottom of each line of music, including markings.
- `Item::bounds()` returns a shape’s `[left, top, right, bottom]`. In the SVG, `data-note` links noteheads, rests, Jianpu digits, and frets to source note IDs.

Coordinates start at the page’s top left and increase rightward and downward. Scale overlays by `page.width` and `page.height`, since a dense system can exceed the requested size. One staff space spans 180 `viewBox` units and displays at 8 pixels, or 12 in large print.

## MusicXML support

Stand reads UTF-8 `score-partwise` files, plain or compressed (`.mxl`). Every part must have the same measures in the same order. Stand draws repeats and endings as written and numbers the first bar of each later system. The title block shows the text printed on the file’s first page, or else its metadata.

| Feature | Support and limits |
| --- | --- |
| Staves | Multiple voices, one to five lines, small staves, cross-staff beams, clef changes, cue notes, ties, lyrics, dynamics, part brackets and braces, chord symbols and diagrams, and percussion. A key change inside a bar appears at the next bar. |
| Rhythm | Maxima through 1024th notes and rests. Tuplets show numbers, ratios, and brackets as written. Beams can cross barlines within a line. Tempo marks support dotted beats, rates, and beat-to-beat changes, but not `metronome-note` groups. |
| Pitch | Shape notes, quarter tones in notes and key signatures, sori, koron, and figured bass. Stand ignores figured-bass extensions and octave limits in key signatures. |
| Phrasing | Slurs pair by number across voices and staves, and glissandi and slides within one staff. Slurs arch over the notes between their ends and can be dashed. Stand ignores control points and omits any curve missing an end. Arpeggios span one chord, and tremolos one or two notes. |
| TAB | Each note needs a string number, counted from 1 on the top line. A missing fret prints as `?`. Arrows show bends, and lines show whammy-bar dips. The title block names capos and any tuning but standard guitar’s. |
| Symbols in text | Stand uses Alto outlines or text such as percussion names. Other private-use characters depend on the viewer’s fonts. |

Spacing and text sizes were tuned on 240 scores and checked on 950 others, to fit as much legible music on a page as possible. Legibility is modeled from published reading limits, not tested on readers.

Stand places a rest automatically if its display position is invalid. It rejects unsupported clefs and scores over three million XML nodes.

### Recovery

By default, Stand repairs common XML errors, accepts octaves −1 and 10, infers two staves from numbered clefs and notes, takes a missing duration from the note value, moves notes on missing staves to the part’s last staff, and prints a rest for any note it can’t read. **Check stderr or `Score::warnings` for repairs.** A misplaced end tag can change the music.

To disable repairs, pass `--strict` or call `Score::parse_strict`. Neither mode validates the MusicXML schema. `stand_engraver::repair_xml` repairs any XML.

## Development

Run the same checks as [CI](.github/workflows/ci.yml).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run font.py --check
```

`cargo run --locked --example proof -- tests/alto.musicxml` saves the first page as `tests/alto.png`.

The corpus test checks local `.xml` and `.musicxml` files for page bounds, text overlaps, and two-bar previews. List any files it should reject in `STAND_EXPECT_REJECTS`, without extensions and separated by spaces.

```sh
STAND_CORPUS=/path/to/scores cargo test --locked --test corpus -- --ignored --nocapture
```

To change Stand Alto, edit [alto.py](alto.py) and run `uv run font.py` to regenerate the [glyph table](src/font.rs). Add `--export output/alto` to write UFO, OpenType, and SMuFL metadata files.

## License

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE)
