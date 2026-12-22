use super::*;
use std::{collections::BTreeSet, fmt::Write};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// Distinguish Alto from older faces in shared SVG sheets.
const FACE: &str = "a";
const UNITS_PER_SPACE: f32 = 180.;
const GLYPH_SCALE: f32 = UNITS_PER_SPACE / 250.;

fn q(spaces: f32) -> i32 {
    (spaces * UNITS_PER_SPACE).round() as i32
}

impl Page {
    /// Render the page as SVG, embedding only the music glyphs it uses.
    pub fn svg(&self) -> String {
        let (pixels, style) = if self.large_print {
            (12., r#" font-family="sans-serif" font-weight="bold""#)
        } else {
            (8., "")
        };
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" fill="currentColor"{style}><defs>"#,
            self.width * pixels,
            self.height * pixels,
            q(self.width),
            q(self.height)
        );
        let mut seen = BTreeSet::new();
        for item in &self.items {
            if let Shape::Glyph { code, .. } = item.shape
                && seen.insert(code)
            {
                write!(
                    svg,
                    r#"<g id="{FACE}{code:X}"><path transform="scale(1,-1)" d="{}"/></g>"#,
                    font::glyph(code).1
                )
                .unwrap();
            }
        }
        svg.push_str("</defs>");
        let mut groups = self.groups.iter().peekable();
        for (index, item) in self.items.iter().enumerate() {
            if let Some(&&(start, _, key, strings)) = groups.peek()
                && start == index
            {
                write!(
                    svg,
                    r#"<g class="staff" data-key="{key}" data-strings="{strings}">"#
                )
                .unwrap();
            }
            item.write_svg(&mut svg, self.large_print).unwrap();
            if groups.peek().is_some_and(|g| g.1 == index + 1) {
                svg.push_str("</g>");
                groups.next();
            }
        }
        svg.push_str("</svg>");
        svg
    }
}

impl Item {
    fn write_svg(&self, svg: &mut String, large: bool) -> std::fmt::Result {
        let (x, y) = (q(self.x), q(self.y));
        match &self.shape {
            Shape::Digit { text, id } => write!(
                svg,
                r#"<text class="jianpu" data-note="{}" x="{x}" y="{}" text-anchor="middle" font-size="360">{}</text>"#,
                escape(id),
                y + 113,
                escape(text)
            ),
            Shape::Fret { text, id } => write!(
                svg,
                r#"<text class="fret" data-note="{}" x="{x}" y="{}" text-anchor="middle" font-family="sans-serif" font-weight="600" font-size="280">{}</text>"#,
                escape(id),
                y + 101,
                escape(text)
            ),
            Shape::Glyph {
                code,
                scale,
                id,
                color,
            } => {
                write!(
                    svg,
                    r##"<use href="#{FACE}{code:X}" transform="translate({x} {y}) scale({:.4})""##,
                    scale * GLYPH_SCALE
                )?;
                if let Some(rgb) = color {
                    write!(svg, r##" fill="#{:06x}""##, rgb & 0xffffff)?;
                }
                if matches!(code, 0xe0a0..=0xe100 | 0xe1b0..=0xe1bf | 0xe93c..=0xe93d | 0xe95c..=0xe95d | 0xe990)
                {
                    svg.push_str(r#" class="notehead""#);
                }
                if !id.is_empty() {
                    write!(svg, r#" data-note="{}""#, escape(id))?;
                }
                svg.write_str("/>")
            }
            Shape::Line { dx, dy, weight } => write!(
                svg,
                r#"<path d="M{x} {y} L{} {}" stroke="currentColor" stroke-width="{}"/>"#,
                q(self.x + dx),
                q(self.y + dy),
                q(*weight)
            ),
            Shape::Arc { width, rise, dy } => {
                let (a, b) = (x + q(width * 0.25), x + q(width * 0.75));
                let (u, v) = (x + q(*width), y + q(*dy));
                // The return curve thickens the middle but shares both endpoints.
                let h = q(*rise);
                let weight = rise.signum() * if large { 0.36 } else { 0.24 } / width.hypot(*dy);
                let (i, j) = (q(-dy * weight), h + q(width * weight));
                write!(
                    svg,
                    r#"<path d="M{x} {y}C{a} {} {b} {} {u} {v}C{} {} {} {} {x} {y}Z"/>"#,
                    y + h,
                    v + h,
                    b + i,
                    v + j,
                    a + i,
                    y + j
                )
            }
            Shape::Text { text, size, role } => {
                let family = if large { "" } else { r#" font-family="serif""# };
                let bold = if role.contains("bold") {
                    r#" font-weight="bold""#
                } else {
                    ""
                };
                let slanted = role.contains("italic") || *role == "harm implied";
                let italic = if slanted {
                    r#" font-style="italic""#
                } else {
                    ""
                };
                write!(
                    svg,
                    r#"<text x="{x}" y="{y}"{family} font-size="{}" class="{role}"{bold}{italic} text-anchor="middle">{}</text>"#,
                    q(*size),
                    escape(text)
                )
            }
            Shape::Dot => write!(svg, r#"<circle cx="{x}" cy="{y}" r="32"/>"#),
        }
    }
}
