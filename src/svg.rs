use super::*;
use std::collections::BTreeSet;

const UNITS_PER_SPACE: f32 = 180.;
const GLYPH_SCALE: f32 = UNITS_PER_SPACE / 250.;

fn q(spaces: f32) -> i32 {
    (spaces * UNITS_PER_SPACE).round() as i32
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn when(on: bool, attribute: &str) -> &str {
    if on { attribute } else { "" }
}

impl Page {
    /// Render the page as SVG, embedding only the music glyphs it uses.
    pub fn svg(&self) -> String {
        let large = self.large_print;
        let pixels = if large { 12. } else { 8. };
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" fill="currentColor"{}><defs>"#,
            self.width * pixels,
            self.height * pixels,
            q(self.width),
            q(self.height),
            if large {
                r#" font-family="Arial,Helvetica,sans-serif" font-weight="bold""#
            } else {
                r#" font-family="Times New Roman,Times,serif""#
            }
        );
        let mut seen = BTreeSet::new();
        for item in &self.items {
            if let Shape::Glyph { code, .. } = item.shape
                && seen.insert(code)
            {
                svg += &format!(
                    r#"<g id="a{code:X}"><path transform="scale(1,-1)" d="{}"/></g>"#,
                    font::glyph(code).1
                );
            }
        }
        svg += "</defs>";
        let mut groups = self.groups.iter().peekable();
        for (i, item) in self.items.iter().enumerate() {
            if let Some((_, _, key, strings)) = groups.peek().filter(|g| g.0 == i) {
                svg += &format!(r#"<g class="staff" data-key="{key}" data-strings="{strings}">"#);
            }
            svg += &item.svg(large);
            if groups.next_if(|g| g.1 == i + 1).is_some() {
                svg += "</g>";
            }
        }
        svg + "</svg>"
    }
}

impl Item {
    fn svg(&self, large: bool) -> String {
        let (x, y) = (q(self.x), q(self.y));
        match &self.shape {
            Shape::Digit { text, id } => format!(
                r#"<text class="jianpu" data-note="{}" x="{x}" y="{}" text-anchor="middle" font-size="360">{}</text>"#,
                escape(id),
                y + 113,
                escape(text)
            ),
            Shape::Fret { text, id } => format!(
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
                let fill = color.map(|rgb| format!(r##" fill="#{rgb:06x}""##));
                let head = matches!(code, 0xe0a0..=0xe100 | 0xe1b0..=0xe1bf | 0xe93c..=0xe93d | 0xe95c..=0xe95d | 0xe990);
                let note = format!(r#" data-note="{}""#, escape(id));
                format!(
                    r##"<use href="#a{code:X}" transform="translate({x} {y}) scale({:.4} {:.4})"{}{}{}/>"##,
                    across(*code, *scale) * GLYPH_SCALE,
                    scale * GLYPH_SCALE,
                    fill.unwrap_or_default(),
                    when(head, r#" class="notehead""#),
                    when(!id.is_empty(), &note)
                )
            }
            Shape::Line { dx, dy, weight } => format!(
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
                let weight = rise.signum() * if large { 0.36 } else { 0.19 } / width.hypot(*dy);
                let (i, j) = (q(-dy * weight), h + q(width * weight));
                let (c, d, e, f) = (b + i, v + j, a + i, y + j);
                format!(
                    r#"<path d="M{x} {y}C{a} {} {b} {} {u} {v}C{c} {d} {e} {f} {x} {y}Z"/>"#,
                    y + h,
                    v + h
                )
            }
            Shape::Text {
                text,
                size,
                width,
                role,
                color,
            } => {
                let fill = color.map(|rgb| format!(r##" fill="#{rgb:06x}""##));
                let bold = role.contains("bold");
                let regular = !large && !bold;
                // Hold a wider fallback font to the room it has, if the widths are known.
                let length = match text.chars().all(|c| c < '\u{250}') {
                    true => format!(
                        r#" textLength="{}" lengthAdjust="spacingAndGlyphs""#,
                        q(width / if regular { spacing::BOLD } else { 1. })
                    ),
                    false => String::new(),
                };
                format!(
                    r#"<text x="{x}" y="{y}" font-size="{}" class="{role}"{}{}{}{length} text-anchor="middle">{}</text>"#,
                    q(*size),
                    fill.unwrap_or_default(),
                    when(bold, r#" font-weight="bold""#),
                    when(
                        role.contains("italic") || role.contains("implied"),
                        r#" font-style="italic""#
                    ),
                    escape(text)
                )
            }
            Shape::Dot => format!(r#"<circle cx="{x}" cy="{y}" r="40"/>"#),
        }
    }
}
