//! Rasterize the first page of each argument for visual review.
use resvg::{tiny_skia, usvg};
use stand_engraver::Score;
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let opts = usvg::Options::default();
    let fonts = usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        db.set_serif_family("DejaVu Serif");
        db
    });
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    for path in env::args_os().skip(1).map(PathBuf::from) {
        let pages = Score::parse(&fs::read_to_string(&path)?)?.layout(100., 140.);
        let tree = usvg::Tree::from_str(&pages[0].svg(), &opts, &resolvers)?;
        let size = tree.size().to_int_size();
        let mut pixmap =
            tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("page too large")?;
        pixmap.fill(tiny_skia::Color::WHITE);
        resvg::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
        pixmap.save_png(path.with_extension("png"))?;
    }
    Ok(())
}
