# Stand

Stand converts partwise MusicXML to SVG sheet music. Use the CLI to render a score or the Rust library to highlight bars and track them across page breaks as the score reflows.

![Sheet music rendered by Stand](https://github.com/user-attachments/assets/39aa24f8-d7cd-4c5f-9dc8-258ff435bbdc)

## Render a score

Run these commands from the repository root with stable Rust and Cargo.

```sh
mkdir -p output
cargo run --locked -- tests/alto.musicxml output
```

Open `output/page-1.svg` in a browser. Stand embeds glyphs from its [Stand Alto](alto.py) typeface as SVG paths. Lyrics, labels, and fret numbers use the viewer’s fonts.

Install the CLI with `cargo install --locked stand-engraver`, then run `stand-engraver [options] score.musicxml [output-directory]`. The CLI writes `page-1.svg`, `page-2.svg`, and so on, overwriting files with those names. Use an existing directory or omit it to write to the current directory.

For one continuous image without the title block, pass MusicXML to `--excerpt` on standard input.

```sh
cargo run --locked -- --excerpt 64 1 < tests/alto.musicxml > output/excerpt.svg
```

`--excerpt` takes a target width in **staff spaces** and a maximum number of printed bars per line. A staff space is the distance between adjacent lines on a standard staff. The example renders the whole score at one bar per line. To keep only the opening bars, use `Score::truncate` in Rust.

## Choose a notation

For a different view, place one notation flag before the filename or `--excerpt`.

```sh
cargo run --locked -- --shape-seven --large-print tests/alto.musicxml output
cargo run --locked -- --jianpu --excerpt 80 2 < tests/alto.musicxml > output/numbers.svg
```

| View | Output |
| --- | --- |
| `--chords` | One chart of the chord symbols written in all parts. |
| `--nashville` | The same chart with roots and bass notes numbered from the tonic, even in minor keys. |
| `--shape-four`, `--shape-seven` | Four or seven notehead shapes by scale degree. Written shapes take precedence. |
| `--jianpu`, `--jianpu-voice N` | Numbered notation for voice N on each pitched staff. Count voices in order of appearance, starting at 1 (default). In minor keys, `1` marks the relative major tonic. |
| `--chant`, `--mensural` | Four-line square notation or mensural-style noteheads. These previews omit historical rhythms, neumes, and ligatures. |

Use `--large-print` for larger symbols, heavier lines, and bold labels. On pitched staves, `--colors` assigns each note letter a color and `--names` prints note names below the staff.

To add fingerings, choose one guide. Stand uses written pitches and skips unknown fingerings.

- `--harmonica-c` uses Richter tuning. Read `+` as blow, `-` as draw, and `'` as bend.
- `--whistle-d` and `--recorder-c` (Baroque soprano) show first-octave scale fingerings. Read from left to right, starting at the top hole or the recorder’s thumb hole. A filled circle marks a closed hole.

## Use the Rust library

Run `cargo add stand-engraver` in your Rust project. Parse the score once and call `layout` whenever the available space changes. This example uses the CLI’s 100 × 140 staff-space target.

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
    let preview = score.excerpt(100.0, 2);
    std::fs::write("preview.svg", preview.svg())?;
    Ok(())
}
```

Pass `&LayoutOptions` to `layout_with` or `excerpt_with` to switch views without reparsing. In Rust, `NotationMode::Jianpu` uses a zero-based `jianpu_voice` index. Staves without that voice show no digits.

### Match the page to the source

- `Page::bars` holds one `Anchor` per printed bar. Its rectangle spans all parts, from the top staff line to the bottom one.
- `Anchor::ids` lists the source measure IDs. For a missing `id`, Stand uses zero-based part and measure positions (`p0m0`), not the printed measure number. A multimeasure rest retains every ID. `Anchor::count` tells you how many written bars it covers.
- `Anchor::system` indexes `Page::systems` from zero. Each entry gives the top and bottom of a line of music, including markings.
- `Item::bounds()` returns `[left, top, right, bottom]` for a shape. In the SVG, `data-note` links noteheads, rests, Jianpu digits, and frets to source note IDs.

Coordinates start at the top left of each page and increase rightward and downward. A dense system can exceed the requested dimensions, so use `page.width` and `page.height` when scaling overlays. One staff space spans 180 `viewBox` units. The SVG displays it at 8 pixels by default or 12 pixels in large print.

## MusicXML support

Stand reads uncompressed UTF-8 `score-partwise` files. Extract `.mxl` archives first. Parts must have the same measures in the same order. Stand draws repeats and endings as written.

| Feature | Support and limits |
| --- | --- |
| Staves | Multiple voices, one to five lines, cross-staff beams, clef changes, ties, lyrics, dynamics, chord symbols and diagrams, and percussion. |
| Rhythm | Maxima through 1024th notes and rests. Tempo marks support dotted beats, rates, and beat-to-beat changes. Stand skips complex `metronome-note` groups. |
| Pitch | Shape notes, quarter tones in notes and key signatures, sori, koron, and figured bass. Stand ignores figured-bass extensions and octave restrictions in key signatures. |
| Phrasing | Stand pairs slurs and straight glissandi by number within each staff and ignores curve control points. Arpeggios span one chord and tremolo strokes cross one stem. |
| TAB | Each note needs a string number, starting at 1 on the top line. A missing fret prints as `?`. |
| Symbols in text | Stand uses Alto outlines or text equivalents such as `Ped.` and percussion names. Unknown private-use characters depend on the viewer’s fonts. |

Stand places rests automatically if their display positions are invalid. It rejects unsupported clefs and scores over three million XML nodes.

### Recovery

Stand tries to fix common XML errors by default. It also accepts octaves −1 and 10 and can infer two staves from numbered clefs and notes. **Check stderr or `Score::warnings` for repairs.** A misplaced end tag can change the music.

To disable repairs, pass `--strict` before the filename or `--excerpt`, or call `Score::parse_strict`. Neither mode validates the MusicXML schema. Use `stand_engraver::repair_xml` for XML alone.

## Development

Run the same checks as [CI](.github/workflows/ci.yml).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run font.py --check
```

Run `cargo run --locked --example proof -- tests/alto.musicxml` to save the first page as `tests/alto.png`.

The corpus test checks page bounds, estimated text overlaps, and two-bar previews for local `.xml` and `.musicxml` files. By default, every file must parse. To expect specific rejections, set `STAND_EXPECT_REJECTS` to the exact list of filenames without extensions, separated by spaces.

```sh
STAND_CORPUS=/path/to/scores cargo test --locked --test corpus -- --ignored --nocapture
```

The Rust build uses the checked-in [glyph table](src/font.rs). To change Stand Alto, edit [alto.py](alto.py) and run `uv run font.py` to regenerate the table. `uv run font.py --export output/alto` also writes UFO, OpenType, and SMuFL metadata files.

## License

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE)
