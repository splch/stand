# /// script
# dependencies = ["fonttools==4.69.1", "ufoLib2==0.19.1"]
# ///
"""Compile Stand Alto. Run `uv run font.py --help` from the repository root."""

import argparse
import json
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.roundingPen import RoundingPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.transformPen import TransformPen
from fontTools.svgLib.path import parse_path
from ufoLib2 import Font

import alto

TARGET = Path(__file__).with_name("src") / "font.rs"
FAMILY = "Stand Alto"
POSTSCRIPT_NAME = "StandAlto-Regular"
VERSION = "1.003"


def master():
    font = Font()
    font.info.familyName = FAMILY
    font.info.styleName = "Regular"
    font.info.versionMajor, font.info.versionMinor = map(int, VERSION.split("."))
    font.info.unitsPerEm = 4 * alto.SPACE
    font.info.ascender = 800
    font.info.descender = -200
    font.newGlyph(".notdef").width = alto.SPACE
    for code, name, width, path, joins in alto.GLYPHS:
        glyph = font.newGlyph(name)
        glyph.unicode = code
        glyph.width = width
        parse_path(path, RoundingPen(glyph.getPen()))
        if joins:
            right, left = joins
            glyph.appendAnchor(dict(name="stemUpSE", x=width, y=right))
            glyph.appendAnchor(dict(name="stemDownNW", x=0, y=left))
    # Add flags to the quarter note for shorter metronome beats.
    for level, value in enumerate(["16th", "32nd", "64th", "128th", "256th", "512th", "1024th"]):
        g = font.newGlyph(f"metNote{value}Up")
        g.unicode = 0xECA9 + 2 * level
        g.width = 499
        font["metNoteQuarterUp"].draw(g.getPen())
        font[f"flag{value}Up"].draw(TransformPen(g.getPen(), (1, 0, 0, 1, 260, 836)))
    # Mirror a glyph across its baseline, its center or both, or stand it on end.
    across, turned, both = (1, 0, 0, -1, 0), (-1, 0, 0, 1, 1), (-1, 0, 0, -1, 1)
    for code, name, base, (xx, xy, yx, yy, shift) in [
        (0xE004, "bracketBottom", "bracketTop", across),
        (0xE26B, "accidentalParensRight", "accidentalParensLeft", turned),
        (0xE26D, "accidentalBracketRight", "accidentalBracketLeft", turned),
        (0xE4A1, "articAccentBelow", "articAccentAbove", (1, 0, 0, 1, 0)),
        (0xE4C1, "fermataBelow", "fermataAbove", across),
        (0xE568, "ornamentTurnInverted", "ornamentTurn", across),
        (0xE56A, "ornamentTurnUp", "ornamentTurn", (0, 1, 1, 0, 0)),
        (0xE56B, "ornamentTurnUpS", "ornamentTurn", (0, 1, -1, 0, 0.4)),
        (0xE5D5, "brassDoitMedium", "brassScoop", both),
        (0xE5D7, "brassFallLipShort", "brassScoop", turned),
        (0xE5E0, "brassPlop", "brassScoop", across),
        (0xE662, "keyboardPedalHeel2", "keyboardPedalHeel1", across),
        (0xE665, "keyboardPedalToe2", "keyboardPedalToe1", across),
    ]:
        g = font.newGlyph(name)
        g.unicode = code
        width = font[base].width
        g.width = width if xx else round(0.4 * width)
        font[base].draw(TransformPen(g.getPen(), (xx, xy, yx, yy, round(shift * width), 0)))
    # Cross a turn with a stroke.
    g = font.newGlyph("ornamentHaydn")
    g.unicode = 0xE56F
    g.width = font["ornamentTurn"].width
    font["ornamentTurn"].draw(g.getPen())
    parse_path("M266 -70V250H296V-70Z", g.getPen())
    # Mark octave clefs with small time signature digits.
    for code, name, base, digits, x, y in [
        (0xE051, "gClef15mb", "gClef", "15", 140, -735),
        (0xE054, "gClef15ma", "gClef", "15", 280, 1180),
        (0xE05D, "cClef8vb", "cClef", "8", 224, -640),
        (0xE063, "fClef15mb", "fClef", "15", 170, -700),
        (0xE066, "fClef15ma", "fClef", "15", 85, 385),
    ]:
        g = font.newGlyph(name)
        g.unicode = code
        g.width = font[base].width
        font[base].draw(g.getPen())
        for i, digit in enumerate(digits):
            pen = RoundingPen(g.getPen())
            font[f"timeSig{digit}"].draw(TransformPen(pen, (0.5, 0, 0, 0.5, x + 150 * i, y)))
    return font


def staff_spaces(value):
    return round(value / alto.SPACE, 4)


def measure(font):
    metadata = dict(
        fontName=FAMILY,
        fontVersion=float(VERSION),
        engravingDefaults={k: staff_spaces(v) for k, v in alto.DEFAULTS.items()},
        glyphsWithAnchors={},
        glyphAdvanceWidths={},
        glyphBBoxes={},
    )
    for glyph in font:
        if glyph.unicode is None:
            continue
        glyph.draw(bounds := BoundsPen(font))
        left, bottom, right, top = map(staff_spaces, bounds.bounds)
        metadata["glyphAdvanceWidths"][glyph.name] = staff_spaces(glyph.width)
        metadata["glyphBBoxes"][glyph.name] = dict(bBoxSW=[left, bottom], bBoxNE=[right, top])
        if glyph.anchors:
            metadata["glyphsWithAnchors"][glyph.name] = {
                a.name: [staff_spaces(a.x), staff_spaces(a.y)] for a in glyph.anchors
            }
    return metadata


def rust_source(font, metadata):
    # Stand measures Y downwards. Flip bounds and joins here; SVG flips the paths.
    constants = [
        f"pub const {key.removesuffix('Thickness').upper()}: f32 = {value};"
        for key, value in metadata["engravingDefaults"].items()
    ]
    joins = {}
    for name, anchors in metadata["glyphsWithAnchors"].items():
        heights = -anchors["stemUpSE"][1], -anchors["stemDownNW"][1]
        joins.setdefault(heights, []).append(f"0x{font[name].unicode:x}")
    stems = [f"        {' | '.join(codes)} => {heights}," for heights, codes in joins.items()]
    glyphs = []
    for name, width in metadata["glyphAdvanceWidths"].items():
        font[name].draw(pen := SVGPathPen(font, ntos=lambda x: str(round(x))))
        (left, bottom), (right, top) = metadata["glyphBBoxes"][name].values()
        box = [left, -top, right, -bottom]
        glyphs.append(f'        0x{font[name].unicode:x} => ({width}, "{pen.getCommands()}", {box}),')
    return "\n".join(
        [
            "// Generated by font.py from Stand Alto (alto.py).",
            *constants,
            "#[rustfmt::skip]",
            "pub fn stem_y(code: u16, up: bool) -> f32 {",
            "    let (right, left) = match code {",
            *stems,
            "        _ => unreachable!(),",
            "    };",
            "    if up { right } else { left }",
            "}",
            "pub fn glyph(code: u16) -> (f32, &'static str, [f32; 4]) {",
            "    lookup(code).unwrap()",
            "}",
            "#[rustfmt::skip]",
            '#[allow(clippy::approx_constant, reason = "measured bounds in staff spaces")]',
            "pub fn lookup(code: u16) -> Option<(f32, &'static str, [f32; 4])> {",
            "    Some(match code {",
            *glyphs,
            "        _ => return None,",
            "    })",
            "}\n",
        ]
    )


def export(font, metadata, directory):
    directory.mkdir(parents=True, exist_ok=True)
    font.save(directory / "StandAlto.ufo", overwrite=True)
    (directory / "StandAlto.json").write_text(json.dumps(metadata, indent=2) + "\n")
    fb = FontBuilder(font.info.unitsPerEm, isTTF=False)
    fb.setupGlyphOrder(list(font.keys()))
    fb.setupCharacterMap({g.unicode: g.name for g in font if g.unicode is not None})
    metrics, outlines = {}, {}
    for g in font:
        g.draw(pen := T2CharStringPen(g.width, font))
        outlines[g.name] = pen.getCharString()
        metrics[g.name] = (g.width, round(g.getLeftMargin(font) or 0))
    fb.font["head"].fontRevision = float(VERSION)
    names = dict(FullName=FAMILY, FamilyName=FAMILY, Weight="Regular", version=VERSION)
    fb.setupCFF(POSTSCRIPT_NAME, names, outlines, {})
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=font.info.ascender, descent=font.info.descender)
    fb.setupNameTable(
        dict(
            familyName=FAMILY,
            styleName="Regular",
            fullName=FAMILY,
            psName=POSTSCRIPT_NAME,
            version=f"Version {VERSION}",
        )
    )
    boxes = metadata["glyphBBoxes"].values()
    fb.setupOS2(
        sTypoAscender=font.info.ascender,
        sTypoDescender=font.info.descender,
        usWinAscent=round(max(b["bBoxNE"][1] for b in boxes) * alto.SPACE),
        usWinDescent=round(-min(b["bBoxSW"][1] for b in boxes) * alto.SPACE),
    )
    fb.setupPost()
    fb.font.recalcTimestamp = False
    fb.font["head"].created = fb.font["head"].modified = 3850070400  # 2026-01-01, OpenType epoch
    fb.save(directory / "StandAlto.otf")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--export", type=Path, help="also write UFO, OTF and SMuFL metadata here")
    parser.add_argument("--check", action="store_true", help="check src/font.rs instead of replacing it")
    args = parser.parse_args()
    font = master()
    metadata = measure(font)
    source = rust_source(font, metadata)
    if not args.check:
        TARGET.write_text(source)
    elif TARGET.read_text() != source:
        raise SystemExit("src/font.rs is stale; run uv run font.py")
    if args.export:
        export(font, metadata, args.export)
