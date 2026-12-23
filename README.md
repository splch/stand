# Stand

Stand turns MusicXML into sheet music. It lays out a score, draws each page as SVG, and reports where every written bar landed, so an app can highlight or link to it.

It is a Rust library and a command-line program with two small dependencies and its own music font, Stand Alto.

![The opening of Die Forelle for voice and piano, engraved by Stand](reports/excerpt.svg)

## Command line

```sh
cargo install stand-engraver
mkdir -p pages
stand-engraver score.musicxml pages
```

This writes `page-1.svg`, `page-2.svg` and so on. The directory must exist; without one, Stand writes to the current directory. Plain and compressed (`.mxl`) files both work.

To draw a single cropped image, give a width in staff spaces and the most bars per line. Stand reads the score from standard input and writes the SVG to standard output:

```sh
stand-engraver --excerpt 92 3 < score.musicxml > excerpt.svg
```

Options come before the file name or `--excerpt`.

| Option | Effect |
| --- | --- |
| `--large-print` | Draw everything half as large again, with bold sans-serif text |
| `--colors` | Color noteheads by letter name |
| `--names` | Print pitch names below each staff |
| `--breaks` | Keep the file's line and page breaks |
| `--strict` | Turn off repairs, so most damaged files fail |
| `--harmonica-c`, `--whistle-d`, `--recorder-c` | Print fingerings for the written pitches |
| `--chords`, `--nashville` | Chart the file's chord symbols, by letter or by number |
| `--shape-four`, `--shape-seven` | Use shape notes |
| `--jianpu`, `--jianpu-voice N` | Use numbered notation, for the first voice or voice N of each staff |
| `--chant`, `--mensural` | Use chant or mensural noteheads |

## Library

```sh
cargo add stand-engraver
```

```rust
use stand_engraver::{Score, decode};

fn main() -> Result<(), String> {
    let bytes = std::fs::read("score.mxl").map_err(|e| e.to_string())?;
    let score = Score::parse(&decode(bytes)?)?;
    for warning in &score.warnings {
        eprintln!("warning: {warning}");
    }
    for (page, i) in score.layout(100., 140.).iter().zip(1..) {
        std::fs::write(format!("page-{i}.svg"), page.svg()).map_err(|e| e.to_string())?;
        for bar in &page.bars {
            println!("{:?}: {}, {}, {} × {}", bar.ids, bar.x, bar.y, bar.width, bar.height);
        }
    }
    Ok(())
}
```

- All measurements are in staff spaces, the distance between two staff lines, from the top left of the page. The SVG draws a space as 8 pixels, or 12 in large print.
- A parsed `Score` can be laid out again at any size without rereading the file.
- `layout_with` and `excerpt_with` take `LayoutOptions`, which hold the views and reading aids above.
- `page.bars` gives each printed bar's rectangle and its measure IDs from the file. Measures without an ID get one such as `p0m3`, for the first part's fourth measure.
- Notes with an ID in the file carry it in the SVG as `data-note`.
- The SVG embeds the music signs it uses. Words use the reader's own Times, or Arial in large print.

## What it draws

Stand handles songs, piano and ensemble scores, percussion, and TAB with bends, slides and other techniques. It also draws lyrics, chord symbols and diagrams, figured bass, quarter tones and many rarer signs.

It reads partwise MusicXML only, not timewise. It draws repeats as written and does not play music.

## Damaged files

Stand repairs common faults, such as missing end tags, bare ampersands and missing durations, and lists its repairs in `Score::warnings`, up to a limit. A repair is a guess and can change the music, so check the warnings. `--strict` and `Score::parse_strict` turn repairs off, but do not validate the file against the MusicXML schema.

Of 65,897 distinct test documents, 65,872 rendered. That shows they could be read, not that every note was right. See the [recovery report](reports/musicxml-recovery.md).

## Comparison

![Charts comparing Stand with LilyPond, Verovio, alphaTab, MuseScore and OSMD](reports/comparison.svg)

Stand 0.6.0 led on pages, speed and notation drawn. MuseScore spaced notes more evenly, and LilyPond set larger lyrics.

Two cautions:

- The final settings were chosen partly by their results on these scores, which favors Stand a little.
- The tight pages have a cost. The reading model behind the layout scores 0.6.0 16% less legible than 0.5.1, and no reader has tested either.

The [tuning report](reports/engraving-tuning.md) explains the model, the data and the trade-offs.

## Development

Stand needs Rust 1.88 or later. The font script needs [uv](https://docs.astral.sh/uv/).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
uv run font.py --check
```

To review a score by eye, `cargo run --example proof -- score.musicxml` saves its first page as a PNG beside the file. To check a directory of uncompressed scores for clipped signs and overlapping labels:

```sh
STAND_CORPUS=path/to/scores cargo test --release --test corpus -- --ignored --nocapture
```

Stand Alto's outlines are in `alto.py`. After editing them, run `uv run font.py` to regenerate `src/font.rs`. Add `--export DIR` to write the font as OTF and UFO, with SMuFL metadata.

## License

[Apache 2.0](LICENSE). Copyright 2026 Spencer Churchill.
