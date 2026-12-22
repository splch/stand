use stand_engraver::{LayoutOptions, NotationMode::*, Score, Wind};
use std::{env, fs, io::Read, path::PathBuf};

fn main() -> Result<(), String> {
    let mut args = env::args_os().skip(1).peekable();
    let mut strict = false;
    let mut options = LayoutOptions::default();
    while let Some(flag) = args.peek().and_then(|v| v.to_str()) {
        match flag {
            "--large-print" => options.large_print = true,
            "--strict" => strict = true,
            "--colors" => options.colors = true,
            "--names" => options.names = true,
            "--breaks" => options.breaks = true,
            "--harmonica-c" => options.wind = Some(Wind::HarmonicaC),
            "--whistle-d" => options.wind = Some(Wind::WhistleD),
            "--recorder-c" => options.wind = Some(Wind::RecorderC),
            "--chords" => options.mode = ChordChart,
            "--nashville" => options.mode = Nashville,
            "--shape-four" => options.mode = ShapeFour,
            "--shape-seven" => options.mode = ShapeSeven,
            "--jianpu-voice" => {
                args.next();
                options.mode = Jianpu;
                options.jianpu_voice = args
                    .peek()
                    .and_then(|v| v.to_str()?.parse::<usize>().ok()?.checked_sub(1))
                    .ok_or("--jianpu-voice expects a positive integer")?;
            }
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
            .ok_or("usage: stand-engraver [options] score.musicxml [output-directory]")?,
    );
    let mut excerpt = None;
    let bytes = if source.as_os_str() == "--excerpt" {
        let usage =
            "usage: stand-engraver [options] --excerpt width bars-per-line < score.musicxml";
        let mut number = || args.next().and_then(|v| v.into_string().ok()).ok_or(usage);
        let width = number()?.parse().map_err(|_| usage)?;
        excerpt = Some((width, number()?.parse().map_err(|_| usage)?));
        std::io::stdin().lock().bytes().collect()
    } else {
        fs::read(source)
    }
    .map_err(|e| e.to_string())?;
    let xml = stand_engraver::decode(bytes)?;
    let parse = if strict {
        Score::parse_strict
    } else {
        Score::parse
    };
    let score = parse(&xml)?;
    for warning in &score.warnings {
        eprintln!("warning: {warning}");
    }
    if let Some((width, bars)) = excerpt {
        print!("{}", score.excerpt_with(width, bars, &options).svg());
        return Ok(());
    }
    let dir = PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    for (page, i) in score.layout_with(100., 140., &options).iter().zip(1..) {
        let path = dir.join(format!("page-{i}.svg"));
        fs::write(path, page.svg()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
