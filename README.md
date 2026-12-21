# Stand

Stand renders uncompressed, partwise MusicXML as self-contained SVG pages.
The Rust library also returns the positions of bars, staves and systems so you
can highlight a measure or follow a score without parsing SVG.

## Render a score

From the repository root, try the included score with stable Rust:

```sh
mkdir -p output
cargo run -- tests/alto.musicxml output/
```

Open `output/page-1.svg` in a browser. For your own score, choose one of these
commands. Each replaces matching output files.

```sh
cargo run -- score.musicxml output/                         # page-1.svg, page-2.svg, …
cargo run --example proof -- score.musicxml                # first page as score.png (resvg)
cargo run -- --excerpt 80 4 < score.musicxml > excerpt.svg # 80 staff spaces, 4 bars per line
```

## Use the library

```sh
cargo add stand-engraver --git https://github.com/splch/stand --tag v0.1.0
```

Parse once and reuse the score at different page sizes:

```rust
let score = stand_engraver::Score::parse(xml)?;
let pages = score.layout(100., 140.);
let svg = pages[0].svg();
```

One staff space is the distance between adjacent staff lines. Stand measures from
the top left. To normalize a point, divide its coordinates by the returned page’s
width and height. Bars retain every part’s measure IDs in written order. Visible
notes and rests with IDs carry them in `data-note`.

Stand balances systems using minimum column widths and rhythmic spacing. It tracks
ink above and below each staff and reports each system’s vertical bounds in
`Page.systems`. Use `score.excerpt(width, bars_per_line)` for one untitled image.

Stand draws rhythm below standalone tablature. When notation and tablature share
a system, the notation carries the rhythm. Percussion uses written positions or
General MIDI drum keys.

## Check the output

Run `cargo test` for the fixtures. To check a directory of `.xml` and `.musicxml` files:

```sh
STAND_CORPUS=/path/to/scores cargo test --test corpus -- --ignored --nocapture
```

The corpus test reports rejected files and checks bar geometry, system separation,
clipping and text boxes. Inspect the proofs too: these checks miss some collisions
and cannot judge musical accuracy. Stand relies on explicit beams and estimates
text widths. Check dense voices, nested spans, guitar effects across systems,
fractional harmonics and mid-bar clef changes in particular.

## Music symbols

**Stand Alto** covers 86 [SMuFL](https://www.w3.org/2021/03/smufl14/) symbols.
Stand embeds the outlines each page needs. Rendering requires neither Python
nor an installed font.

Edit `alto.py` (250 units per staff space, Y up). Use `uv`
and `rustfmt` to regenerate `src/font.rs` and proof the set:

```sh
uv run font.py --export target/alto  # replaces the OTF, editable UFO, and SMuFL JSON
cp tests/alto.musicxml target/alto/
cargo run --example proof -- target/alto/alto.musicxml  # writes alto.png
cargo test
```

Use `uv run font.py --check` to verify the Rust table without writing files.

Keep half and quarter noteheads equally wide. `tests/alto.rs` checks that they
look distinct on and between staff lines at 6, 8, and 12 pixels per space.
For spacing changes, compare page counts on the same scores and inspect the
proofs at playing size.

## License

Stand and the Stand Alto drawings and generated outlines are licensed under the
[Apache License, Version 2.0](LICENSE).
