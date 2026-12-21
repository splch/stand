use stand_engraver::{LayoutOptions, NotationMode::*, Score, Wind};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), String> {
    let mut args = env::args_os().skip(1).peekable();
    let mut options = LayoutOptions::default();
    while let Some(flag) = args.peek().and_then(|v| v.to_str()) {
        match flag {
            "--large-print" => options.large_print = true,
            "--colors" => options.colors = true,
            "--names" => options.names = true,
            "--harmonica-c" => options.wind = Some(Wind::HarmonicaC),
            "--whistle-d" => options.wind = Some(Wind::WhistleD),
            "--recorder-c" => options.wind = Some(Wind::RecorderC),
            "--chords" => options.mode = ChordChart,
            "--nashville" => options.mode = Nashville,
            "--shape-four" => options.mode = ShapeFour,
            "--shape-seven" => options.mode = ShapeSeven,
            "--jianpu" => options.mode = Jianpu,
            "--chant" => options.mode = Chant,
            "--mensural" => options.mode = Mensural,
            "--excerpt" => break,
            s if s.starts_with("--") => return Err(format!("unknown option: {s}")),
            _ => break,
        }
        args.next();
    }
    let source = PathBuf::from(
        args.next()
            .ok_or("usage: stand-engraver score.musicxml [output-directory]")?,
    );
    if source.as_os_str() == "--excerpt" {
        let usage = "usage: stand-engraver --excerpt width bars-per-line < score.musicxml";
        let mut number = || args.next().and_then(|v| v.into_string().ok()).ok_or(usage);
        let width = number()?.parse().map_err(|_| usage)?;
        let bars = number()?.parse().map_err(|_| usage)?;
        let xml = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
        print!(
            "{}",
            Score::parse(&xml)?
                .excerpt_with(width, bars, &options)
                .svg()
        );
        return Ok(());
    }
    let dir = PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    let xml = fs::read_to_string(source).map_err(|e| e.to_string())?;
    for (i, page) in Score::parse(&xml)?
        .layout_with(100., 140., &options)
        .iter()
        .enumerate()
    {
        fs::write(dir.join(format!("page-{}.svg", i + 1)), page.svg())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
