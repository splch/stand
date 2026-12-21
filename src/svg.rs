use super::*;
use std::{collections::BTreeSet, fmt::Write};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

// Keep Alto's hex prefix distinct from older faces in shared catalog sheets.
const FACE: &str = "a";
fn q(x: f32) -> i32 {
    (x * 180.).round() as i32
}

impl Page {
    /// Emit only the glyphs used on this page. No external resources.
    pub fn svg(&self) -> String {
        let mut s = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" fill="currentColor"><defs>"#,
            self.width * 8.,
            self.height * 8.,
            q(self.width),
            q(self.height)
        );
        let mut seen = BTreeSet::new();
        for i in &self.items {
            if let Shape::Glyph { code, .. } = i.shape
                && seen.insert(code)
            {
                write!(
                    s,
                    r#"<g id="{FACE}{code:X}"><path transform="scale(1,-1)" d="{}"/></g>"#,
                    font::glyph(code).1
                )
                .unwrap();
            }
        }
        s.push_str("</defs>");
        let mut groups = self.groups.iter().peekable();
        for (index, i) in self.items.iter().enumerate() {
            if let Some(&&(start, _, key, strings)) = groups.peek()
                && start == index
            {
                write!(
                    s,
                    r#"<g class="staff" data-key="{key}" data-strings="{strings}">"#
                )
                .unwrap();
            }
            let (x, y) = (q(i.x), q(i.y));
            match &i.shape {
                Shape::Fret{text,id}=>write!(s,r#"<text class="fret" data-note="{}" x="{x}" y="{}" text-anchor="middle" font-family="sans-serif" font-weight="600" font-size="280">{}</text>"#,escape(id),y+101,escape(text)).unwrap(),
                Shape::Glyph{code,scale,id}=>{
                    write!(s,r##"<use href="#{FACE}{code:X}" transform="translate({x} {y}) scale({:.4})""##,scale*0.72).unwrap();
                    if matches!(code,0xe0a0..=0xe100) {s.push_str(r#" class="notehead""#);}
                    if !id.is_empty(){write!(s,r#" data-note="{}""#,escape(id)).unwrap();}
                    s.push_str("/>");
                }
                Shape::Line{dx,dy,weight}=>write!(s,r#"<path d="M{x} {y} L{} {}" stroke="currentColor" stroke-width="{}"/>"#,q(i.x+dx),q(i.y+dy),q(*weight)).unwrap(),
                Shape::Arc{width,rise,dy}=>{
                    let (a,b)=(x+q(width*0.25),x+q(width*0.75));
                    let (u,v)=(x+q(*width),y+q(*dy));
                    let h=q(*rise);let k=h+q(rise.signum()*0.24);
                    write!(s,r#"<path d="M{x} {y}C{a} {} {b} {} {u} {v}C{b} {} {a} {} {x} {y}Z"/>"#,y+h,v+h,v+k,y+k).unwrap();
                }
                Shape::Text{text,size,role}=>{
                    let style=if *role=="harm implied" {r#" font-style="italic""#}else{""};
                    write!(s,r#"<text x="{x}" y="{y}" font-family="serif" font-size="{}" class="{role}"{style} text-anchor="middle">{}</text>"#,q(*size),escape(text)).unwrap();
                }
                Shape::Dot=>write!(s,r#"<circle cx="{x}" cy="{y}" r="32"/>"#).unwrap(),
            }
            if groups.peek().is_some_and(|g| g.1 == index + 1) {
                s.push_str("</g>");
                groups.next();
            }
        }
        s.push_str("</svg>");
        s
    }
}
