# XML recovery in Stand

Across 65,897 distinct documents, recovery let Stand render **44 more scores** than the baseline. Two needed XML repair, and 42 needed MusicXML-specific handling. Applications can call `repair_xml` on any XML document.

## How Stand repairs a document

Stand leaves the XML untouched if [roxmltree](https://docs.rs/roxmltree/0.21.3/roxmltree/) accepts it. After a syntax error, Stand can escape stray ampersands, quote attribute values, remove identical duplicate attributes, and insert or remove end tags. It then parses the result once more.

**Where should a missing end tag go?** Here the first `dims` lacks one.

```xml
<inventory>
  <item><dims><width>2</width><price>9</price></item>
  <item><dims><width>4</width></dims><price>5</price></item>
</inventory>
```

The second item shows that `price` belongs under `item`, so Stand inserts `</dims>` before the first `<price>`. Waiting until `</item>` would put the price inside the dimensions. The same rule keeps a note’s duration outside its pitch.

Repair stops at 64 MiB of input, 256 edits, or 256 levels of nesting, and declines internal DTD subsets and conflicting duplicate attributes. Both parses enforce the three-million-node limit.

Check stderr or `Score::warnings` for repairs, since the SVG carries no warning. `--strict` and `Score::parse_strict` disable them. Neither mode validates the MusicXML schema.

## Corpus results

The harness read the first declared root file from each MXL archive and grouped identical XML by SHA-256. Collection rows count every file. The last row counts each document once.

| Collection | Input files | Stand at `65ce8a9` accepted | With recovery |
| --- | ---: | ---: | ---: |
| Catalog PDMX | 43,129 | 43,069 | 43,109 |
| Assets PDMX | 40,196 | 40,179 | 40,191 |
| Public cases | 3,598 | 3,070 | 3,334 |
| Score exports | 2,814 | 2,811 | 2,811 |
| **Distinct XML documents** | **65,897** | **65,828** | **65,872** |

Of 89,737 files, 23,840 repeated another file’s XML. The 3,598 public cases held just 203 distinct documents, so two repairs account for all 264 additional files accepted there.

Of the 44 additional scores, 40 used octaves −1 or 10, which Stand kept as written. Two omitted the staff count, but their opening clefs and notes identified staves 1 and 2. Two contained unescaped ampersands in font names.

The other 25 documents still failed: nine exceeded size or resource limits, eight had unsupported accidentals or alterations, three had octave errors, two lacked TAB strings, two had orphan chords, and one was empty. The timing scan, which excluded grace notes and chord followers, found zero durations in 124 documents and no decimal or missing ones.

The harness also checked item and bar bounds, system order, and two-bar SVG previews. Stand laid out 520,463 pages with recovery, up from 519,333. One score had three items outside the page in both runs. The prototype kept every previously accepted score. These checks cannot establish musical accuracy.

## Controlled damage tests

The experiment took 25 development and 25 held-out scores from each collection, chosen by content hash. Duplicates counted in the first collection only. Each file contained the target elements in at most 250,000 bytes. The harness damaged one copy at a time in memory.

| Test | Restored original tree | Well-formed but different | Rejected |
| --- | ---: | ---: | ---: |
| Initial algorithm, 100 development scores × 10 defects | 787 | 213 | 0 |
| Revised algorithm, same development cases | 1,000 | 0 | 0 |
| Revised algorithm, 100 held-out scores × 10 defects | 1,000 | 0 | 0 |
| Held-out scores, one additional end tag deleted by hash | 99 | 1 | 0 |
| Held-out scores, missing pitch end plus bare ampersands | 100 | 0 | 0 |
| Held-out scores, cut inside the first octave end tag | 0 | 0 | 100 |

Five defects removed an end tag: from the root, first measure, first note, first pitch, or first octave. The others transposed letters in an end tag, inserted a stray end tag, removed attribute quotes, duplicated an attribute, or added bare ampersands.

The first prototype misplaced 100 pitch boundaries and 13 note boundaries and missed 100 transpositions. The revised prototype learned from intact siblings and corrected transpositions. Stand’s smaller implementation, with only general tag rules, matched it on the held-out set.

A match required identical bytes, or the same element names, attributes, child order, and trimmed text. Python’s ElementTree comparison ignores comments, processing instructions, and namespace prefixes. Separate examples covered SVG, RSS, configuration XML, word-processing XML, KML, plist, Unicode, CDATA, comments, and processing instructions.

**A successful parse can hide a mistake.** Without `</movement-number>`, one score became well-formed XML with the wrong nesting. The element appeared only once, leaving little evidence for its boundary. A file cut inside a closing tag still fails.

## Lessons from other readers

Browsers track open elements and active formatting. In the [HTML standard’s misnested formatting example](https://html.spec.whatwg.org/multipage/parsing.html#misnested-tags:-b-i-/b-/i), `<p>1<b>2<i>3</b>4</i>5</p>` parses like `<p>1<b>2<i>3</i></b><i>4</i>5</p>`: the parser reopens italics for 4. [Blink’s tree builder](https://chromium.googlesource.com/chromium/src/third_party/+/refs/heads/main/blink/renderer/core/html/parser/html_tree_builder.cc) implements these rules and bounds repeated work.

[XML 1.0](https://www.w3.org/TR/xml/#dt-fatal) requires normal processing to stop after a fatal error, so Stand repairs a copy and parses it afresh. An HTML parser could restructure empty elements such as `<chord/>` under [HTML’s self-closing rules](https://html.spec.whatwg.org/multipage/parsing.html#parse-error-non-void-html-element-start-tag-with-trailing-solidus). [libxml2’s generic recovery mode](https://gnome.pages.gitlab.gnome.org/libxml2/html/parser_8h.html) leaves its behavior unspecified.

| Reader or format | Recovery mechanism | Lesson for Stand |
| --- | --- | --- |
| [CSS](https://www.w3.org/TR/css-syntax-3/#error-handling) | Skips a bad declaration and resumes at a syntax boundary. | Isolate a bad optional mark when its note is intact. |
| [PNG](https://www.w3.org/TR/png-3/) | A decoder may ignore unknown ancillary chunks, but unknown critical chunks prevent reliable extraction. | Place a rest automatically. Flag missing pitches. |
| [qpdf](https://qpdf.readthedocs.io/en/stable/cli.html#option-show-xref) | Rebuilds damaged PDF cross-references from surviving objects. | Reconstruct missing values from evidence in the file. |
| [Excel](https://support.microsoft.com/en-us/excel/repair-a-corrupted-workbook) | Separates workbook repair from extraction of surviving values and formulas. | Distinguish a partial preview from a complete score. |
| [music21](https://music21.org/music21docs/_modules/music21/musicxml/xmlToM21.html#musicXMLTypeToType) | Recognizes Guitar Pro 5.2’s `32th` spelling of `32nd`. | Use exact aliases with regression fixtures. Never fuzzy-match pitch or rhythm. |
| [MuseScore Studio 4.6](https://github.com/musescore/MuseScore/blob/v4.6.0/src/importexport/musicxml/internal/musicxml/import/importmusicxmlnoteduration.cpp#L117-L175) | Compares specified timing with note type, dots, and time modification, and handles discrepancies case by case. | Use notation when timing is missing. Preserve valid explicit timing. |
| [OpenSheetMusicDisplay](https://github.com/opensheetmusicdisplay/opensheetmusicdisplay/blob/84f896a17d2613094b4d1ff6a082d1ab39ebe9e3/src/MusicalScore/ScoreIO/InstrumentReader.ts#L584-L703) | Records a skipped element’s location and can advance past a failed note by its known duration. | Leave a visible gap so later notes stay aligned. |

## Why timing needs a separate check

These tests ran `--excerpt 64 1` at `65ce8a9` against a clean reference from the same build. A separate preprocessor simulated repairs.

| Trial | Result |
| --- | --- |
| Two successive quarter notes at one division per quarter | The noteheads were at x = 1427 and 6197. Changing the first duration from `1` to `1.0`, deleting it, or writing `bad` put both at x = 1427. |
| Rewrite each eligible duration in `tests/alto.musicxml` as an equivalent decimal | 41 of 60 trials changed the SVG. All 60 rendered. |
| Remove each eligible duration | 41 of 60 trials changed the SVG. All 60 rendered. |
| Reconstruct each missing value from type, dots, and divisions before invoking Stand | All 60 SVGs matched byte for byte, but only 59 durations matched. |
| Change each `32nd` type to the known exporter typo `32th` | Stand rejected all three trials. Correcting that token restored each SVG. |
| Cut the file after measure 12 or inside its final note | Stand rejected both cuts. Keeping only complete measures and closing the outer tags restored 12 measures after the first cut and 11 after the second. |

Alto uses 64 divisions per quarter on two staves. The trials excluded grace notes, chord followers, full-measure rests, and notes with time modifications.

In measure 12, the whole-note symbol on staff 2 spans 320 divisions, matching the five quarter beats on staff 1. Inferring 256 divisions from the symbol lost a beat without changing the SVG. MusicXML allows [intended duration to differ from printed rhythm](https://www.w3.org/2021/06/musicxml40/musicxml-reference/elements/duration/), so Stand preserves explicit timing.

Since these trials, Stand reads decimal timing in both modes. With recovery on, it also infers a missing or unreadable duration from type, dots, and time modification, and logs a warning.
