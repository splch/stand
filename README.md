# Stand

Stand is a Rust library and command-line tool that turns partwise MusicXML into SVG sheet music. The library also gives you a rectangle for each printed bar, so you can highlight a measure or follow it across page breaks when the score reflows.

## Render a score

With current stable Rust and Cargo, run these commands from the repository root:

```sh
mkdir -p output
cargo run --locked -- tests/alto.musicxml output
```

Open `output/page-1.svg` in a browser. The [sample score](tests/alto.musicxml) fits on one page and uses all 86 glyphs in Stand Alto, the built-in music typeface. Stand embeds the music symbols as SVG paths. Lyrics, labels, and fret numbers use the viewer’s text fonts.

To install the CLI from this checkout, run `cargo install --locked --path .`. Then use `stand-engraver score.musicxml [output-directory]`. It writes `page-1.svg`, `page-2.svg`, and so on, replacing files with those names. The directory must already exist and defaults to the current directory.

For one continuous image without the title block, pipe MusicXML through `--excerpt`:

```sh
cargo run --locked -- --excerpt 64 1 < tests/alto.musicxml > output/excerpt.svg
```

The arguments are the target width in **staff spaces** and the maximum number of printed bars per line. One staff space is the distance between adjacent lines on a standard staff. This example puts each bar on its own line. The image includes the whole score; use `Score::truncate` to keep only the opening bars.

## Use the Rust library

From another Rust project, run `cargo add --path /path/to/stand`. Parse once, then call `layout` again whenever the available space changes. The CLI uses the same 100 × 140 staff-space target as this example:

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

- `Page::bars` contains one `Anchor` per printed bar across all parts. Its rectangle spans the top staff line to the bottom staff line. `system` indexes the line of music on that page, starting at zero.
- `Anchor::ids` holds the MusicXML measure IDs. If a measure lacks an `id`, Stand uses zero-based part and measure positions, such as `p0m0`, rather than the printed measure number. A collapsed multimeasure rest keeps all its IDs; `count` gives the number of written bars it covers.
- `Page::systems` gives the top and bottom of each system including markings. For individual shapes, `Item::bounds()` returns `[left, top, right, bottom]`. The SVG exposes note IDs on noteheads, rests, and frets through `data-note`.

Coordinates start at the top left of each page and increase rightward and downward. A dense system can exceed the requested dimensions, so use `page.width` and `page.height` when scaling overlays. One staff space equals 8 pixels at the SVG’s default size or 180 units in its `viewBox`.

## MusicXML support

Use uncompressed UTF-8 MusicXML with a `score-partwise` root. Stand matches measures by position, so every part must have the same number of measures in the same order. Extract `.mxl` archives before rendering. Stand draws repeats and endings as written rather than expanding them into playback order.

Stand handles multiple voices and staves, cross-staff beams, clef changes, ties, slurs, lyrics, chord symbols and diagrams, dynamics, percussion, and tablature. TAB notes need a string number, with string 1 at the top. A missing fret appears as `?` rather than an open string.

Stand implements a subset of MusicXML. It ignores some elements and rejects others, including unsupported clefs and note values. Check the rendered score when trying a new exporter.

## Development

Run the same checks as [CI](.github/workflows/ci.yml):

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run font.py --check
```

For a visual check, `cargo run --locked --example proof -- tests/alto.musicxml` saves the first page as `tests/alto.png`. To check a local directory of `.xml` and `.musicxml` scores for clipping and overlapping labels, run:

```sh
STAND_CORPUS=/path/to/scores cargo test --locked --test corpus -- --ignored --nocapture
```

The Rust build uses the checked-in [glyph table](src/font.rs). To change Stand Alto, edit [alto.py](alto.py) and run `uv run font.py` to regenerate the table. `uv run font.py --export output/alto` also writes UFO, OpenType, and SMuFL metadata files.

## License

[Apache License 2.0](LICENSE) · [NOTICE](NOTICE)
