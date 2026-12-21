use stand_engraver::Score;
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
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
        print!("{}", Score::parse(&xml)?.excerpt(width, bars).svg());
        return Ok(());
    }
    let dir = PathBuf::from(args.next().unwrap_or_else(|| ".".into()));
    let xml = fs::read_to_string(source).map_err(|e| e.to_string())?;
    for (i, page) in Score::parse(&xml)?.layout(100., 140.).iter().enumerate() {
        fs::write(dir.join(format!("page-{}.svg", i + 1)), page.svg())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
