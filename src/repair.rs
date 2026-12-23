use roxmltree::{Document, Error, ParsingOptions};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

// Bound the edits and the nesting of malformed input.
const LIMIT: usize = 256;

/// Return well-formed XML unchanged or try one repair pass.
/// Inferred end tags can change the document's meaning.
pub fn repair_xml(xml: &str) -> Result<Cow<'_, str>, String> {
    let mut reader = Reader::default();
    reader.parse(xml, true)?;
    Ok(reader.fixed.map_or(Cow::Borrowed(xml), Cow::Owned))
}

// The parsed document borrows either the input or the repaired copy.
#[derive(Default)]
pub(super) struct Reader {
    fixed: Option<String>,
}

impl Reader {
    pub fn parse<'a>(
        &'a mut self,
        xml: &'a str,
        recover: bool,
    ) -> Result<(Document<'a>, Vec<String>), String> {
        let options = || ParsingOptions {
            allow_dtd: true,
            nodes_limit: 3_000_000,
            ..Default::default()
        };
        let mut warnings = Vec::new();
        let mut result = Document::parse_with_options(xml, options());
        if recover
            && xml.len() <= 1 << 26
            && let Err(error) = &result
            && can_repair(error)
            && let Some(fixed) = fix(xml, &mut warnings)
        {
            result = Document::parse_with_options(self.fixed.insert(fixed), options());
        }
        match result {
            Ok(doc) => Ok((doc, warnings)),
            Err(Error::NodesLimitReached) => Err("MusicXML exceeds 3 million nodes".into()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn can_repair(error: &Error) -> bool {
    matches!(
        error,
        Error::UnexpectedCloseTag(..)
            | Error::UnclosedRootNode
            | Error::UnexpectedEndOfStream
            | Error::InvalidName(_)
            | Error::MalformedEntityReference(_)
            | Error::InvalidChar2(..)
            | Error::DuplicatedAttribute(..)
            | Error::UnknownToken(_)
    )
}

// An open element's name and its children's names and positions.
type Open<'a> = (&'a str, Vec<(&'a str, usize)>);

// Later siblings can reveal where a missing end tag belongs.
fn fix(xml: &str, warnings: &mut Vec<String>) -> Option<String> {
    let mut stack: Vec<Open> = vec![];
    let mut pairs = HashSet::new();
    let mut missing = vec![];
    let mut edits = vec![];
    let mut i = 0;
    // Drop a tag that the end of the file cuts short.
    let whole = xml;
    let cut = xml.rfind('<').filter(|&at| !xml[at..].contains('>'));
    let xml = &xml[..cut.unwrap_or(xml.len())];
    while i < xml.len() {
        if edits.len() + missing.len() > LIMIT {
            return None;
        }
        let s = &xml[i..];
        if !s.starts_with('<') {
            let end = s.find('<').unwrap_or(s.len());
            ampersands(&s[..end], i, &mut edits)?;
            i += end;
            continue;
        }
        if s.starts_with("<!") || s.starts_with("<?") {
            // Leave comments, CDATA and processing instructions untouched.
            let end = match s {
                s if s.starts_with("<?") => "?>",
                s if s.starts_with("<!--") => "-->",
                s if s.starts_with("<![CDATA[") => "]]>",
                s if s.starts_with("<!DOCTYPE") && !s[..s.find('>')?].contains('[') => ">",
                _ => return None,
            };
            i += s.find(end)? + end.len();
            continue;
        }

        let start = i;
        let close = s.starts_with("</");
        i += if close { 2 } else { 1 };
        let name = xml[i..].split([' ', '\r', '\n', '\t', '/', '>']).next()?;
        if name.is_empty() || name.contains('<') {
            return None;
        }
        i += name.len();
        if close {
            i = xml.len() - xml[i..].trim_start().strip_prefix('>')?.len();
            let Some(pos) = stack.iter().rposition(|e| e.0 == name) else {
                edits.push((start..i, String::new(), "removed stray end tag"));
                continue;
            };
            while stack.len() > pos + 1 {
                let open = stack.pop()?;
                missing.push((open, stack.last()?.0, start));
            }
            let (_, children) = stack.pop()?;
            if pairs.len() < 65_536 {
                pairs.extend(children.into_iter().map(|(child, _)| (name, child)));
            }
            continue;
        }

        if let Some((_, children)) = stack.last_mut().filter(|p| p.1.len() < LIMIT) {
            children.push((name, start));
        }
        i = attributes(xml, i, &mut edits)?;
        if xml[i..].starts_with("/>") {
            i += 2;
        } else if stack.len() < LIMIT {
            stack.push((name, vec![]));
            i += 1;
        } else {
            return None;
        }
    }

    while let Some(open) = stack.pop() {
        missing.push((open, stack.last().map_or("", |p| p.0), xml.len()));
    }
    // Close before the first likely sibling, otherwise at the parent's end.
    for ((name, children), parent, end) in missing {
        let misplaced = |&(child, _): &(&str, usize)| {
            !pairs.contains(&(name, child)) && (child == name || pairs.contains(&(parent, child)))
        };
        let at = children.into_iter().find(misplaced).map_or(end, |c| c.1);
        let action = if at == xml.len() {
            "inserted end tag at end of file (possible truncation)"
        } else {
            "inserted end tag"
        };
        edits.push((at..at, format!("</{name}>"), action));
    }
    if xml.len() < whole.len() {
        let action = "removed half a tag at end of file (possible truncation)";
        edits.push((xml.len()..whole.len(), String::new(), action));
    }
    if edits.is_empty() || edits.len() > LIMIT {
        return None;
    }
    edits.sort_by_key(|e| e.0.start);
    let mut out = String::with_capacity(xml.len());
    let mut last = 0;
    for (Range { start, end }, new, action) in edits {
        out.push_str(whole.get(last..start)?);
        out.push_str(&new);
        warnings.push(format!("byte {start}: {action}"));
        last = end;
    }
    out.push_str(&whole[last..]);
    Some(out)
}

type Edit = (Range<usize>, String, &'static str);

// Skip quoted values so a literal > cannot end the tag.
fn attributes(xml: &str, mut i: usize, edits: &mut Vec<Edit>) -> Option<usize> {
    let mut seen = BTreeMap::new();
    loop {
        let rest = xml[i..].trim_start();
        let start = xml.len() - rest.len();
        if rest.starts_with('>') || rest.starts_with("/>") {
            return Some(start);
        }
        if i == start || edits.len() >= LIMIT {
            return None;
        }
        let (key, raw) = rest.split_once('=')?;
        let key = key.trim_end();
        if key.is_empty() || key.contains(['<', '>']) {
            return None;
        }
        let raw = raw.trim_start();
        let at = xml.len() - raw.len();
        let (value, quoted) = match raw.chars().next()? {
            q @ ('"' | '\'') => (raw[1..].split_once(q)?.0, true),
            _ => {
                let (value, tail) = raw.split_at(raw.find([' ', '\r', '\n', '\t', '>'])?);
                let empty = tail.starts_with('>').then(|| value.strip_suffix('/'));
                let value = empty.flatten().unwrap_or(value);
                if value.is_empty() || value.contains(['<', '"', '\'', '=']) {
                    return None;
                }
                (value, false)
            }
        };
        let end = at + value.len() + if quoted { 2 } else { 0 };
        if let Some(old) = seen.insert(key, value) {
            if old != value || key.starts_with("xmlns") {
                return None;
            }
            edits.push((i..end, String::new(), "removed duplicate attribute"));
        } else if quoted {
            ampersands(value, at + 1, edits)?;
        } else {
            edits.push((at..at, "\"".into(), "opened attribute quote"));
            ampersands(value, at, edits)?;
            edits.push((end..end, "\"".into(), "closed attribute quote"));
        }
        i = end;
    }
}

fn ampersands(text: &str, offset: usize, edits: &mut Vec<Edit>) -> Option<()> {
    for (i, _) in text.match_indices('&') {
        let s = &text[i + 1..];
        let name = s
            .split(|c: char| !c.is_alphanumeric() && !"_:-.#".contains(c))
            .next()?;
        if !name.is_empty() && s[name.len()..].starts_with(';') {
            continue;
        }
        if edits.len() >= LIMIT {
            return None;
        }
        let at = offset + i;
        edits.push((at..at + 1, "&amp;".into(), "escaped ampersand"));
    }
    Some(())
}
