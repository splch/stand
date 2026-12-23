# XML recovery in Stand

Across 65,897 distinct documents, recovery let Stand render **44 more scores** than commit `65ce8a9` and lost none. Two needed XML repair, and 42 needed MusicXML-specific handling.

## How Stand repairs a document

Stand leaves XML untouched if [roxmltree](https://docs.rs/roxmltree/0.21.3/roxmltree/) accepts it. After a syntax error, it can escape stray ampersands, quote attribute values, remove identical duplicate attributes, and insert or remove end tags. It then parses the result once more.

Intact siblings show where a missing end tag goes. Here the second item shows that `price` belongs under `item`, so Stand inserts `</dims>` before the first `<price>`. The same rule keeps a note’s duration outside its pitch.

```xml
<inventory>
  <item><dims><width>2</width><price>9</price></item>
  <item><dims><width>4</width></dims><price>5</price></item>
</inventory>
```

Repair stops at 64 MiB of input, 256 edits, or 256 levels of nesting, and declines internal DTD subsets and conflicting duplicate attributes.

## Corpus results

Collection rows count every file. The last row counts each distinct document once.

| Collection | Input files | `65ce8a9` accepted | With recovery |
| --- | ---: | ---: | ---: |
| Catalog PDMX | 43,129 | 43,069 | 43,109 |
| Assets PDMX | 40,196 | 40,179 | 40,191 |
| Public cases | 3,598 | 3,070 | 3,334 |
| Score exports | 2,814 | 2,811 | 2,811 |
| **Distinct XML documents** | **65,897** | **65,828** | **65,872** |

The public cases held just 203 distinct documents, so two repairs account for all 264 additional files there.

Of the 44 additional scores, 40 used octaves −1 or 10, two omitted the staff count, and two contained unescaped ampersands. Of the 25 that still failed, nine exceeded size or resource limits, eight had unsupported accidentals or alterations, three had octave errors, two lacked TAB strings, two had orphan chords, and one was empty. Stand now drops a note it can’t read and carries on, so fewer may fail today. The corpus has not been rerun since.

These counts cannot establish musical accuracy.

## Controlled damage tests

The experiment damaged one copy at a time of 100 development and 100 held-out scores. The ten defects were a missing end tag (root, first measure, note, pitch, or octave), a misspelled or stray end tag, missing attribute quotes, a duplicate attribute, and bare ampersands.

| Test | Restored | Well-formed but different | Rejected |
| --- | ---: | ---: | ---: |
| Initial algorithm, development scores × 10 defects | 787 | 213 | 0 |
| Revised algorithm, same cases | 1,000 | 0 | 0 |
| Revised algorithm, held-out scores × 10 defects | 1,000 | 0 | 0 |
| Held-out scores, one more end tag deleted | 99 | 1 | 0 |
| Held-out scores, missing pitch end and bare ampersands | 100 | 0 | 0 |
| Held-out scores, cut inside the first octave end tag | 0 | 0 | 100 |

The revised algorithm learned from intact siblings and corrected transposed letters. Stand’s smaller implementation matched it on the held-out set.

**A successful parse can hide a mistake.** Without `</movement-number>`, one score became well-formed XML with the wrong nesting, because the element appeared only once.

## Why timing needs its own check

At `65ce8a9`, a first duration of `1.0`, `bad`, or nothing put two successive notes at the same position without an error. Removing each duration in `tests/alto.musicxml` in turn changed the SVG in 41 of 60 trials.

Rebuilding the missing value from type, dots, and divisions restored all 60 SVGs but only 59 durations. The exception is a whole-note symbol that lasts five beats. MusicXML allows [duration to differ from printed rhythm](https://www.w3.org/2021/06/musicxml40/musicxml-reference/elements/duration/), so Stand keeps explicit timing and infers only what is missing.

## Lessons from other readers

- [XML 1.0](https://www.w3.org/TR/xml/#dt-fatal) stops normal processing after a fatal error, so Stand repairs a copy and parses it afresh. [HTML’s rules](https://html.spec.whatwg.org/multipage/parsing.html#parse-error-non-void-html-element-start-tag-with-trailing-solidus) would restructure empty elements such as `<chord/>`.
- [CSS](https://www.w3.org/TR/css-syntax-3/#error-handling) skips a bad declaration and resumes at a boundary. Stand likewise isolates a bad mark when its note is intact.
- [qpdf](https://qpdf.readthedocs.io/en/stable/cli.html#option-show-xref) rebuilds PDF cross-references from surviving objects. Stand rebuilds missing values from evidence in the file.
- [MuseScore Studio](https://github.com/musescore/MuseScore/blob/v4.6.0/src/importexport/musicxml/internal/musicxml/import/importmusicxmlnoteduration.cpp#L117-L175) compares timing with the printed value case by case.
- [OpenSheetMusicDisplay](https://github.com/opensheetmusicdisplay/opensheetmusicdisplay/blob/84f896a17d2613094b4d1ff6a082d1ab39ebe9e3/src/MusicalScore/ScoreIO/InstrumentReader.ts#L584-L703) advances past a failed note by its duration. Stand does the same, usually leaving a rest, so later notes stay aligned.
