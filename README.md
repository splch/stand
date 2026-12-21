# Stand

Stand converts partwise MusicXML to SVG sheet music. Use the CLI to render a score or the Rust library to highlight bars and track them across page breaks as the score reflows.

![Sheet music rendered by Stand](https://github.com/user-attachments/assets/39aa24f8-d7cd-4c5f-9dc8-258ff435bbdc)

## Render a score

With stable Rust and Cargo, run from the repository root:

```sh
mkdir -p output
cargo run --locked -- tests/alto.musicxml output
```

Open `output/page-1.svg` in a browser. The one-page [sample](tests/alto.musicxml) uses all 86 glyphs in Stand Alto, the built-in music typeface. Stand embeds music symbols as SVG paths. Lyrics, labels, and fret numbers use the viewer’s fonts.

Install the CLI with `cargo install --locked --path .`, then run `stand-engraver score.musicxml [output-directory]`. The CLI writes `page-1.svg`, `page-2.svg`, and so on, overwriting files with those names. Use an existing directory or omit it to write to the current directory.

For one continuous image without the title block, pass MusicXML to `--excerpt` on standard input:

```sh
cargo run --locked -- --excerpt 64 1 < tests/alto.musicxml > output/excerpt.svg
```

`--excerpt` takes a target width in **staff spaces** and a maximum number of printed bars per line. A staff space is the distance between adjacent lines on a standard staff. The example renders the whole score at one bar per line. To keep only the opening bars, use `Score::truncate` in Rust.

## Use the Rust library

Run `cargo add --path /path/to/stand` in your Rust project. Parse the score once and call `layout` whenever the available space changes. This example uses the CLI’s 100 × 140 staff-space target:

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

### Match the page to the source

- `Page::bars` holds one `Anchor` per printed bar. Its rectangle spans all parts, from the top staff line to the bottom one.
- `Anchor::ids` lists the source measure IDs. For a missing `id`, Stand uses zero-based part and measure positions (`p0m0`), not the printed measure number. A multimeasure rest retains every ID. `Anchor::count` tells you how many written bars it covers.
- `Anchor::system` indexes `Page::systems` from zero. Each entry gives the top and bottom of a line of music, including markings.
- `Item::bounds()` returns `[left, top, right, bottom]` for a shape. In the SVG, `data-note` links noteheads, rests, and frets to source note IDs.

Coordinates start at the top left of each page and increase rightward and downward. A dense system can exceed the requested dimensions, so use `page.width` and `page.height` when scaling overlays. One staff space equals 8 pixels at the SVG’s default size or 180 units in its `viewBox`.

## MusicXML support

Extract `.mxl` archives first. Stand reads uncompressed UTF-8 MusicXML with a `score-partwise` root. It matches measures by position, so all parts must have the same number of measures in the same order. Stand draws repeats and endings as written, not in playback order.

Stand handles multiple voices and staves, cross-staff beams, clef changes, ties, slurs, lyrics, chord symbols and diagrams, dynamics, percussion, and tablature. TAB notes need a string number, with string 1 at the top. A missing fret appears as `?` rather than an open string.

Stand ignores some MusicXML elements and rejects others, including unsupported clefs and note values. Check the output when you switch exporters.

## Development

Run the same checks as [CI](.github/workflows/ci.yml):

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run font.py --check
```

Run `cargo run --locked --example proof -- tests/alto.musicxml` to save the first page as `tests/alto.png` for review. To check local `.xml` and `.musicxml` scores for clipping and overlapping labels, run:

```sh
STAND_CORPUS=/path/to/scores cargo test --locked --test corpus -- --ignored --nocapture
```

The Rust build uses the checked-in [glyph table](src/font.rs). To change Stand Alto, edit [alto.py](alto.py) and run `uv run font.py` to regenerate the table. `uv run font.py --export output/alto` also writes UFO, OpenType, and SMuFL metadata files.

## License

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE)
