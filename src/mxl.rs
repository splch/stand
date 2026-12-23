use roxmltree::{Document, ParsingOptions};

// Refuse to inflate archives beyond this size.
const LIMIT: usize = 1 << 28;

/// Read the MusicXML text from the bytes of a plain or compressed (`.mxl`) file.
pub fn decode(bytes: Vec<u8>) -> Result<String, String> {
    if !bytes.starts_with(b"PK") {
        return Ok(characters(bytes));
    }
    let container = entry(&bytes, "META-INF/container.xml")?;
    let options = ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let container = Document::parse_with_options(&container, options).map_err(|e| e.to_string())?;
    let mut nodes = container.descendants();
    let score = nodes.find_map(|n| n.attribute("full-path"));
    entry(&bytes, score.ok_or("no score in the MXL container")?)
}

// Read UTF-8, UTF-16 with a byte order mark, or the Latin alphabet a file declares.
// Bytes that fit none become U+FFFD, which the score reports as a repair.
fn characters(bytes: Vec<u8>) -> String {
    let wide = |join: fn([u8; 2]) -> u16| {
        let units = bytes[2..].as_chunks().0.iter().map(|&b| join(b));
        String::from_utf16_lossy(&units.collect::<Vec<_>>())
    };
    match bytes.as_slice() {
        [0xff, 0xfe, ..] => return wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => return wide(u16::from_be_bytes),
        _ => (),
    }
    String::from_utf8(bytes).unwrap_or_else(|e| {
        let bytes = e.as_bytes();
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_lowercase();
        let declared = head.split("?>").next().unwrap_or("");
        if ["iso-8859-1", "windows-1252", "latin1"]
            .iter()
            .any(|s| declared.contains(s))
        {
            bytes.iter().map(|&b| char::from(b)).collect()
        } else {
            String::from_utf8_lossy(bytes).into_owned()
        }
    })
}

fn number<const N: usize>(bytes: &[u8], at: usize) -> Option<usize> {
    let field = bytes.get(at..at.checked_add(N)?)?;
    Some(field.iter().rev().fold(0, |n, &b| n << 8 | usize::from(b)))
}

// Find a file through the ZIP central directory, which always records its size.
fn entry(zip: &[u8], name: &str) -> Result<String, String> {
    let find = || {
        let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06")?;
        let mut at = number::<4>(zip, end + 16)?;
        while zip.get(at..)?.starts_with(b"PK\x01\x02") {
            let label = at + 46..at + 46 + number::<2>(zip, at + 28)?;
            if zip.get(label.clone())? == name.as_bytes() {
                let start = number::<4>(zip, at + 42)?;
                let skip = number::<2>(zip, start + 26)? + number::<2>(zip, start + 28)?;
                let data = start + 30 + skip..start + 30 + skip + number::<4>(zip, at + 20)?;
                return Some((number::<2>(zip, at + 10)?, zip.get(data)?));
            }
            at = label.end + number::<2>(zip, at + 30)? + number::<2>(zip, at + 32)?;
        }
        None
    };
    let (method, data) = find().ok_or_else(|| format!("no readable '{name}' in the archive"))?;
    let bytes = match method {
        0 => data.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, LIMIT)
            .map_err(|e| format!("'{name}': {e}"))?,
        _ => return Err(format!("'{name}' uses an unsupported compression method")),
    };
    Ok(characters(bytes))
}
